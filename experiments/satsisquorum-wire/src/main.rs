//! Finite, in-memory local protocol experiment; never publishes to a public relay.
//! All keys, cases and test messages are synthetic and discarded at process exit.

use futures_util::{SinkExt, StreamExt};
use nostr::nips::nip59::UnwrappedGift;
use nostr::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::{WebSocketStream, accept_async_with_config, client_async};

const PARTICIPANTS: usize = 200;
const CANDIDATES: usize = PARTICIPANTS - 2;
const PANEL_SEATS: usize = 7 + 10;
const BOT_INBOX: usize = PANEL_SEATS * 2 + 1;
const GIFT_WRAPS: usize = PANEL_SEATS * 4 + 2;
const SESSIONS: usize = PANEL_SEATS + 3;
const FRAME_DEADLINE: Duration = Duration::from_secs(5);
const RUN_DEADLINE: Duration = Duration::from_secs(90);

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
type Socket = WebSocketStream<TcpStream>;

fn require(ok: bool, why: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(why.into()) }
}

/// The only accepted address comes from our own loopback relay. Rebuild the
/// socket address from a fixed IPv4 literal and the generated local port. No
/// DNS, proxy, environment-controlled host, command-line URL, or public relay.
fn local_endpoint(url: &RelayUrl) -> Result<SocketAddr> {
    let port = url
        .as_str_without_trailing_slash()
        .strip_prefix("ws://127.0.0.1:")
        .ok_or("non-loopback relay URL refused")?
        .parse::<u16>()?;
    require(port != 0, "invalid local relay port")?;
    Ok(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port))
}

/// This is deliberately not a deployable Nostr relay. It recognizes only this
/// fixed test's finite expected identities, finite pre-signed event set, and exact
/// test REQ shapes; no listeners survive the experiment.
fn valid_fixture_auth(event: &Event, expected: PublicKey, challenge: &str, url: &RelayUrl) -> bool {
    let expected_tags = EventBuilder::auth(challenge, url.clone())
        .build(expected)
        .tags;
    event.verify().is_ok()
        && event.pubkey == expected
        && event.kind == Kind::Authentication
        && event.content.is_empty()
        && event.tags == expected_tags
        && Timestamp::now()
            .as_secs()
            .abs_diff(event.created_at.as_secs())
            <= 30
}

async fn reply(ws: &mut Socket, msg: RelayMessage<'_>) -> Result<()> {
    timeout(FRAME_DEADLINE, ws.send(Message::Text(msg.as_json().into()))).await??;
    Ok(())
}

async fn server_read(ws: &mut Socket) -> Result<Option<ClientMessage<'static>>> {
    match timeout(FRAME_DEADLINE, ws.next()).await? {
        None | Some(Ok(Message::Close(_))) => Ok(None),
        Some(Ok(Message::Text(t))) if t.len() <= 64 * 1024 => {
            Ok(Some(ClientMessage::from_json(t.as_bytes())?))
        }
        _ => Err("fixture server refused frame".into()),
    }
}

async fn serve_fixture(
    listener: TcpListener,
    url: &RelayUrl,
    allowlist: BTreeSet<EventId>,
    identities: Vec<PublicKey>,
) -> Result<()> {
    use std::collections::BTreeMap;
    require(identities.len() == SESSIONS, "wrong fixed session count")?;
    let mut store: BTreeMap<EventId, Event> = BTreeMap::new();
    for (index, identity) in identities.into_iter().enumerate() {
        let (stream, peer) = timeout(FRAME_DEADLINE, listener.accept()).await??;
        require(
            peer.ip() == IpAddr::V4(Ipv4Addr::LOCALHOST),
            "non-loopback client refused",
        )?;
        let config = WebSocketConfig::default()
            .max_message_size(Some(64 * 1024))
            .max_frame_size(Some(64 * 1024));
        let mut ws = timeout(
            FRAME_DEADLINE,
            accept_async_with_config(stream, Some(config)),
        )
        .await??;
        let challenge = Keys::generate().public_key().to_hex();
        let probe = SubscriptionId::new("local-auth-probe");
        match server_read(&mut ws).await? {
            Some(ClientMessage::Req {
                subscription_id,
                filters,
            }) if subscription_id.as_ref() == &probe
                && filters.len() == 1
                && filters[0].as_ref() == &Filter::new().kind(Kind::Metadata).limit(1) => {}
            _ => return Err("expected fixed auth probe".into()),
        }
        reply(&mut ws, RelayMessage::auth(challenge.clone())).await?;
        reply(
            &mut ws,
            RelayMessage::closed(probe, "auth-required: fixture authentication"),
        )
        .await?;
        match server_read(&mut ws).await? {
            Some(ClientMessage::Auth(event)) => {
                let valid = valid_fixture_auth(event.as_ref(), identity, &challenge, url);
                reply(
                    &mut ws,
                    RelayMessage::ok(
                        event.id,
                        valid,
                        if valid {
                            ""
                        } else {
                            "restricted: fixture auth rejected"
                        },
                    ),
                )
                .await?;
                require(valid, "fixture auth failed")?;
            }
            _ => return Err("expected fixture auth event".into()),
        }
        // Bounded finite requests from known synthetic clients. No live subscription forwarding.
        let mut closed = false;
        for _ in 0..512 {
            let Some(message) = server_read(&mut ws).await? else {
                closed = true;
                break;
            };
            match message {
                ClientMessage::Event(event) => {
                    let valid = index == 0
                        && allowlist.contains(&event.id)
                        && event.verify().is_ok()
                        && !store.contains_key(&event.id);
                    if valid {
                        store.insert(event.id, event.as_ref().clone());
                    }
                    reply(
                        &mut ws,
                        RelayMessage::ok(
                            event.id,
                            valid,
                            if valid {
                                ""
                            } else {
                                "blocked: fixture write refused"
                            },
                        ),
                    )
                    .await?;
                }
                ClientMessage::Req {
                    subscription_id,
                    filters,
                } => {
                    let sub = subscription_id.into_owned();
                    let metadata_filter =
                        Filter::new().kind(Kind::Metadata).limit(PARTICIPANTS + 1);
                    let availability_filter =
                        Filter::new().kind(Kind::TextNote).limit(CANDIDATES + 1);
                    let inbox_limit = if index == 0 {
                        BOT_INBOX
                    } else if index == PANEL_SEATS + 1 {
                        1
                    } else {
                        2
                    };
                    let own_inbox = Filter::new()
                        .kind(Kind::GiftWrap)
                        .pubkey(identity)
                        .limit(inbox_limit);
                    let kind = if filters.len() != 1 {
                        None
                    } else if index == 0 && filters[0].as_ref() == &metadata_filter {
                        Some(Kind::Metadata)
                    } else if index == 0 && filters[0].as_ref() == &availability_filter {
                        Some(Kind::TextNote)
                    } else if filters[0].as_ref() == &own_inbox {
                        Some(Kind::GiftWrap)
                    } else {
                        None
                    };
                    if let Some(kind) = kind {
                        for event in store.values().filter(|e| {
                            e.kind == kind
                                && (kind != Kind::GiftWrap || e.tags.public_keys().eq([&identity]))
                        }) {
                            reply(&mut ws, RelayMessage::event(sub.clone(), event.clone())).await?;
                        }
                        reply(&mut ws, RelayMessage::eose(sub)).await?;
                    } else {
                        reply(
                            &mut ws,
                            RelayMessage::closed(sub, "restricted: fixed fixture query refused"),
                        )
                        .await?;
                    }
                }
                ClientMessage::Close(_) => {}
                _ => return Err("unsupported fixture message".into()),
            }
        }
        require(closed, "fixture frame limit exceeded")?;
    }
    require(
        store.len() == allowlist.len(),
        "fixture relay store count mismatch",
    )?;
    Ok(())
}

async fn connect(url: &RelayUrl) -> Result<(Socket, RelayUrl)> {
    let target = local_endpoint(url)?;
    let stream = timeout(FRAME_DEADLINE, TcpStream::connect(target)).await??;
    require(stream.peer_addr()? == target, "nonlocal socket refused")?;
    let local_handshake = format!("ws://{target}/");
    let (ws, response) = timeout(FRAME_DEADLINE, client_async(local_handshake, stream)).await??;
    require(
        response.status().as_u16() == 101,
        "WebSocket upgrade failed",
    )?;
    Ok((ws, url.clone()))
}

async fn send(ws: &mut Socket, msg: ClientMessage<'_>) -> Result<()> {
    timeout(FRAME_DEADLINE, ws.send(Message::Text(msg.as_json().into()))).await??;
    Ok(())
}

async fn receive(ws: &mut Socket) -> Result<RelayMessage<'static>> {
    let next = timeout(FRAME_DEADLINE, ws.next())
        .await?
        .ok_or("relay connection ended")??;
    match next {
        Message::Text(text) => {
            require(text.len() <= 64 * 1024, "unexpected oversized test frame")?;
            Ok(RelayMessage::from_json(text.as_bytes())?)
        }
        _ => Err("unexpected WebSocket frame".into()),
    }
}

async fn ack(ws: &mut Socket, id: EventId, expected: bool) -> Result<()> {
    match receive(ws).await? {
        RelayMessage::Ok {
            event_id, status, ..
        } => require(
            event_id == id && status == expected,
            "wrong relay acknowledgement",
        ),
        _ => Err("expected relay event acknowledgement".into()),
    }
}

async fn authenticate(ws: &mut Socket, url: &RelayUrl, key: &Keys) -> Result<()> {
    let subid = SubscriptionId::new("local-auth-probe");
    send(
        ws,
        ClientMessage::req(
            subid.clone(),
            vec![Filter::new().kind(Kind::Metadata).limit(1)],
        ),
    )
    .await?;
    let challenge = match receive(ws).await? {
        RelayMessage::Auth { challenge } => challenge.into_owned(),
        _ => return Err("missing NIP-42 challenge".into()),
    };
    match receive(ws).await? {
        RelayMessage::Closed {
            subscription_id, ..
        } => {
            require(
                subscription_id.as_ref() == &subid,
                "auth probe was not closed",
            )?;
        }
        _ => return Err("unauthenticated query was not refused".into()),
    }
    let event = EventBuilder::auth(challenge, url.clone()).sign_with_keys(key)?;
    event.verify()?;
    let id = event.id;
    send(ws, ClientMessage::auth(event)).await?;
    ack(ws, id, true).await
}

async fn publish_fixture(ws: &mut Socket, event: Event) -> Result<()> {
    let id = event.id;
    send(ws, ClientMessage::event(event)).await?;
    ack(ws, id, true).await
}

async fn query(
    ws: &mut Socket,
    sub: &'static str,
    filter: Filter,
    cap: usize,
) -> Result<Vec<Event>> {
    let subid = SubscriptionId::new(sub);
    send(ws, ClientMessage::req(subid.clone(), vec![filter])).await?;
    let mut found = Vec::new();
    for _ in 0..=cap {
        match receive(ws).await? {
            RelayMessage::Event {
                subscription_id,
                event,
            } => {
                require(
                    subscription_id.as_ref() == &subid,
                    "unexpected subscription",
                )?;
                require(found.len() < cap, "too many query results")?;
                event.verify()?;
                found.push(event.into_owned());
            }
            RelayMessage::EndOfStoredEvents(id) => {
                require(id.as_ref() == &subid, "wrong EOSE")?;
                send(ws, ClientMessage::close(subid)).await?;
                return Ok(found);
            }
            _ => return Err("unexpected reply during bounded readback".into()),
        }
    }
    Err("missing EOSE after bounded readback".into())
}

async fn expect_closed(ws: &mut Socket, sub: &'static str, filter: Filter) -> Result<()> {
    let subid = SubscriptionId::new(sub);
    send(ws, ClientMessage::req(subid.clone(), vec![filter])).await?;
    match receive(ws).await? {
        RelayMessage::Closed {
            subscription_id, ..
        } => require(
            subscription_id.as_ref() == &subid,
            "wrong rejected subscription",
        ),
        _ => Err("expected local relay to refuse fixture query".into()),
    }
}

fn ids(events: &[Event]) -> BTreeSet<EventId> {
    events.iter().map(|event| event.id).collect()
}

fn metadata_fixture(key: &Keys, role: &str, ordinal: usize) -> Result<Event> {
    let meta = Metadata::new()
        .name(format!("LOCAL-TEST-{role}-{ordinal:03}"))
        .about("Private synthetic SatsIsquorum protocol fixture; no real account or human.");
    Ok(EventBuilder::metadata(&meta).sign_with_keys(key)?)
}

/// Construct one real NIP-17 rumor with independent recipient and sender wraps,
/// holding plaintext and secret keys only in process memory.
async fn wrap_pair(sender: &Keys, receiver: &Keys, body: &str) -> Result<[Event; 2]> {
    let rumor =
        EventBuilder::private_msg_rumor(receiver.public_key(), body).build(sender.public_key());
    let to_receiver =
        EventBuilder::gift_wrap(sender, &receiver.public_key(), rumor.clone(), []).await?;
    let to_sender = EventBuilder::gift_wrap(sender, &sender.public_key(), rumor, []).await?;
    require(
        to_receiver.id != to_sender.id,
        "gift-wrap copies not distinct",
    )?;
    Ok([to_receiver, to_sender])
}

async fn verify_dm(
    key: &Keys,
    event: &Event,
    sender: &Keys,
    recipient: &Keys,
    body: &str,
) -> Result<()> {
    event.verify()?;
    require(event.kind == Kind::GiftWrap, "expected sealed gift wrap")?;
    let gift = UnwrappedGift::from_gift_wrap(key, event).await?;
    require(gift.rumor.id.is_some(), "missing DM rumor ID")?;
    gift.rumor.verify_id()?;
    require(
        gift.sender == sender.public_key() && gift.rumor.pubkey == sender.public_key(),
        "wrong DM author",
    )?;
    require(
        gift.rumor.kind == Kind::PrivateDirectMessage && gift.rumor.content == body,
        "wrong DM body or rumor kind",
    )?;
    require(
        gift.rumor.tags.public_keys().eq([&recipient.public_key()]),
        "wrong DM rumor recipient",
    )
}

async fn run() -> Result<Value> {
    // Fixed population: buyer, seller, and 198 candidates, plus one bot key.
    let actors: Vec<Keys> = (0..PARTICIPANTS).map(|_| Keys::generate()).collect();
    let bot = Keys::generate();
    let distinct = actors
        .iter()
        .map(Keys::public_key)
        .chain([bot.public_key()])
        .collect::<BTreeSet<_>>();
    require(
        distinct.len() == PARTICIPANTS + 1,
        "duplicate ephemeral fixture keys",
    )?;
    let metadata: Vec<Event> = actors
        .iter()
        .enumerate()
        .map(|(i, k)| {
            metadata_fixture(
                k,
                if i == 0 {
                    "BUYER"
                } else if i == 1 {
                    "SELLER"
                } else {
                    "CANDIDATE"
                },
                i,
            )
        })
        .chain([metadata_fixture(&bot, "SATSISQUORUM-BOT", 0)])
        .collect::<Result<_>>()?;
    let availability: Vec<Event> = actors.iter().enumerate().skip(2).map(|(i, k)| {
        Ok(EventBuilder::text_note(format!("PRIVATE SYNTHETIC TEST FIXTURE: candidate {i:03} available for local case review; no public posting or human applicant"))
            .tag(Tag::public_key(bot.public_key())).sign_with_keys(k)?)
    }).collect::<Result<_>>()?;
    // Two disjoint fixed fixture panels ordered by their generated public keys.
    // This sorting is a reproducible test selection, NOT a secure random jury.
    let mut roster: Vec<usize> = (2..PARTICIPANTS).collect();
    roster.sort_by_key(|i| actors[*i].public_key());
    let seats = &roster[..PANEL_SEATS];
    let unrelated_index = roster[PANEL_SEATS];
    let mut pairs = Vec::new();
    for (ordinal, actor_index) in seats.iter().copied().enumerate() {
        let panel = if ordinal < 7 { 7 } else { 10 };
        let invitation_body = format!(
            "PRIVATE SYNTHETIC TEST FIXTURE: invitation for panel {panel}, roster seat {ordinal}; no real dispute"
        );
        let ack_body = format!(
            "PRIVATE SYNTHETIC TEST FIXTURE: acknowledgement for panel {panel}, roster seat {ordinal}; no real dispute"
        );
        let invitation = wrap_pair(&bot, &actors[actor_index], &invitation_body).await?;
        let acknowledgement = wrap_pair(&actors[actor_index], &bot, &ack_body).await?;
        pairs.push((
            actor_index,
            invitation_body,
            ack_body,
            invitation,
            acknowledgement,
        ));
    }
    let receipt_body = satsisquorum::case_flow::delivered_receipt_fixture_body();
    let receipt = wrap_pair(&actors[0], &bot, &receipt_body).await?;
    let wraps: Vec<Event> = pairs
        .iter()
        .flat_map(|(_, _, _, inv, ack)| inv.iter().chain(ack.iter()).cloned())
        .chain(receipt.iter().cloned())
        .collect();
    require(ids(&wraps).len() == GIFT_WRAPS, "duplicate gift wraps")?;
    let all: Vec<Event> = metadata
        .iter()
        .chain(availability.iter())
        .chain(wraps.iter())
        .cloned()
        .collect();
    require(
        all.len() == PARTICIPANTS + 1 + CANDIDATES + GIFT_WRAPS,
        "wrong bounded fixture count",
    )?;
    let allowlist = ids(&all);
    require(allowlist.len() == all.len(), "duplicate fixture event IDs")?;

    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).await?;
    let address = listener.local_addr()?;
    require(address.ip().is_loopback(), "nonlocal relay bind refused")?;
    let relay_url = RelayUrl::parse(&format!("ws://{address}/"))?;
    let server = serve_fixture(
        listener,
        &relay_url,
        allowlist,
        std::iter::once(bot.public_key())
            .chain(seats.iter().map(|i| actors[*i].public_key()))
            .chain([actors[0].public_key(), actors[unrelated_index].public_key()])
            .collect(),
    );

    let client = async {
        let (mut publisher, url) = connect(&relay_url).await?;
        authenticate(&mut publisher, &url, &bot).await?;
        for event in all {
            publish_fixture(&mut publisher, event).await?;
        }
        // A valid but unlisted synthetic note must be refused by the fixture gate.
        let extra =
            EventBuilder::text_note("PRIVATE LAB: should not be admitted").sign_with_keys(&bot)?;
        let extra_id = extra.id;
        send(&mut publisher, ClientMessage::event(extra)).await?;
        ack(&mut publisher, extra_id, false).await?;

        let metadata_back = query(
            &mut publisher,
            "profiles",
            Filter::new().kind(Kind::Metadata).limit(PARTICIPANTS + 1),
            PARTICIPANTS + 1,
        )
        .await?;
        require(
            ids(&metadata_back) == ids(&metadata) && metadata_back.len() == metadata.len(),
            "metadata readback mismatch",
        )?;
        require(
            metadata_back
                .iter()
                .map(|e| e.pubkey)
                .collect::<BTreeSet<_>>()
                == distinct,
            "metadata authors mismatch",
        )?;
        let availability_back = query(
            &mut publisher,
            "candidate-availability",
            Filter::new().kind(Kind::TextNote).limit(CANDIDATES + 1),
            CANDIDATES + 1,
        )
        .await?;
        require(
            ids(&availability_back) == ids(&availability)
                && availability_back.len() == availability.len(),
            "availability readback mismatch",
        )?;

        let verified_candidates = availability_back
            .iter()
            .map(|e| e.pubkey)
            .collect::<BTreeSet<_>>();
        require(
            verified_candidates.len() == CANDIDATES
                && verified_candidates
                    .iter()
                    .take(PANEL_SEATS)
                    .copied()
                    .eq(seats.iter().map(|i| actors[*i].public_key())),
            "wire-derived fixture roster mismatch",
        )?;
        let bot_dm = query(
            &mut publisher,
            "bot-dm",
            Filter::new()
                .kind(Kind::GiftWrap)
                .pubkey(bot.public_key())
                .limit(BOT_INBOX),
            BOT_INBOX,
        )
        .await?;
        let expected_bot_ids = pairs
            .iter()
            .flat_map(|(_, _, _, inv, ack)| [inv[1].id, ack[0].id])
            .chain([receipt[0].id])
            .collect::<BTreeSet<_>>();
        require(
            ids(&bot_dm) == expected_bot_ids && bot_dm.len() == BOT_INBOX,
            "bot gift-wrap readback mismatch",
        )?;
        for (actor_index, invitation_body, ack_body, invitation, acknowledgement) in &pairs {
            let sender_copy = bot_dm
                .iter()
                .find(|e| e.id == invitation[1].id)
                .ok_or("missing sender copy")?;
            let received_reply = bot_dm
                .iter()
                .find(|e| e.id == acknowledgement[0].id)
                .ok_or("missing reply")?;
            verify_dm(
                &bot,
                sender_copy,
                &bot,
                &actors[*actor_index],
                invitation_body,
            )
            .await?;
            verify_dm(&bot, received_reply, &actors[*actor_index], &bot, ack_body).await?;
        }
        let received_receipt = bot_dm
            .iter()
            .find(|e| e.id == receipt[0].id)
            .ok_or("missing receipt")?;
        verify_dm(&bot, received_receipt, &actors[0], &bot, &receipt_body).await?;
        let receipt_transition = satsisquorum::case_flow::verify_delivered_receipt(
            received_receipt,
            &bot,
            actors[0].public_key(),
        )
        .await?;
        require(
            receipt_transition["status"] == "PASS_RETURNED_GIFT_TO_RECEIPT_STATE"
                && receipt_transition["state"] == "COLLECTING_EVIDENCE"
                && receipt_transition["selected_jurors"] == 7
                && receipt_transition["review_clock_started"] == false
                && receipt_transition["funds_authorized"] == false,
            "receipt transition mismatch",
        )?;
        require(
            satsisquorum::case_flow::verify_delivered_receipt(
                received_receipt,
                &actors[unrelated_index],
                actors[0].public_key(),
            )
            .await
            .is_err(),
            "receipt accepted by nonrecipient",
        )?;
        require(
            satsisquorum::case_flow::verify_delivered_receipt(
                received_receipt,
                &bot,
                actors[1].public_key(),
            )
            .await
            .is_err(),
            "receipt accepted for wrong buyer",
        )?;
        publisher.close(None).await?;

        let mut candidate_wraps = 0;
        for (actor_index, invitation_body, ack_body, invitation, acknowledgement) in &pairs {
            let actor = &actors[*actor_index];
            let (mut recipient, url) = connect(&relay_url).await?;
            authenticate(&mut recipient, &url, actor).await?;
            let candidate_dm = query(
                &mut recipient,
                "candidate-dm",
                Filter::new()
                    .kind(Kind::GiftWrap)
                    .pubkey(actor.public_key())
                    .limit(2),
                2,
            )
            .await?;
            require(
                ids(&candidate_dm)
                    == [invitation[0].id, acknowledgement[1].id]
                        .into_iter()
                        .collect()
                    && candidate_dm.len() == 2,
                "candidate gift-wrap readback mismatch",
            )?;
            let received_invitation = candidate_dm
                .iter()
                .find(|e| e.id == invitation[0].id)
                .ok_or("missing invitation")?;
            let reply_copy = candidate_dm
                .iter()
                .find(|e| e.id == acknowledgement[1].id)
                .ok_or("missing reply copy")?;
            verify_dm(actor, received_invitation, &bot, actor, invitation_body).await?;
            verify_dm(actor, reply_copy, actor, &bot, ack_body).await?;
            require(
                UnwrappedGift::from_gift_wrap(&actors[unrelated_index], received_invitation)
                    .await
                    .is_err(),
                "nonrecipient decrypted gift",
            )?;
            candidate_wraps += candidate_dm.len();
            recipient.close(None).await?;
        }

        let (mut buyer, url) = connect(&relay_url).await?;
        authenticate(&mut buyer, &url, &actors[0]).await?;
        let buyer_dm = query(
            &mut buyer,
            "buyer-dm",
            Filter::new()
                .kind(Kind::GiftWrap)
                .pubkey(actors[0].public_key())
                .limit(1),
            1,
        )
        .await?;
        require(
            ids(&buyer_dm) == ids(&[receipt[1].clone()]) && buyer_dm.len() == 1,
            "buyer receipt copy readback mismatch",
        )?;
        verify_dm(&actors[0], &buyer_dm[0], &actors[0], &bot, &receipt_body).await?;
        buyer.close(None).await?;

        let (mut unrelated, url) = connect(&relay_url).await?;
        authenticate(&mut unrelated, &url, &actors[unrelated_index]).await?;
        expect_closed(
            &mut unrelated,
            "disallowed-dm-read",
            Filter::new()
                .kind(Kind::GiftWrap)
                .pubkey(actors[seats[0]].public_key())
                .limit(2),
        )
        .await?;
        let unrelated_dm = query(
            &mut unrelated,
            "unrelated-own-dm",
            Filter::new()
                .kind(Kind::GiftWrap)
                .pubkey(actors[unrelated_index].public_key())
                .limit(2),
            2,
        )
        .await?;
        require(unrelated_dm.is_empty(), "unexpected unrelated gift wrap")?;
        unrelated.close(None).await?;

        Ok(json!({
            "status": "PASS_LOCAL_WEBSOCKET_ROUNDTRIP",
            "loopback_only": true,
            "public_relay_connections": 0,
            "actual_public_accounts_created": 0,
            "synthetic_participant_identities": PARTICIPANTS,
            "synthetic_bot_identities": 1,
            "metadata_verified_by_readback": metadata_back.len(),
            "availability_verified_by_readback": availability_back.len(),
            "gift_wrap_envelopes_verified_by_readback": bot_dm.len() + candidate_wraps + buyer_dm.len(),
            "dm_messages_roundtripped": PANEL_SEATS * 2 + 1,
            "verified_fixture_panel_sizes": [7, 10],
            "verified_fixture_panel_invitations": PANEL_SEATS,
            "verified_fixture_panel_acknowledgements": PANEL_SEATS,
            "verified_disjoint_panel_roster_from_readback": true,
            "selection_scope": "Deterministic fixture ordering only; not random jury selection or integration with receipt case state.",
            "receipt_transition": receipt_transition,
            "receipt_wrong_buyer_and_recipient_rejected": true,
            "recipient_and_sender_copies_verified": true,
            "nonrecipient_decryption_rejected": true,
            "nonrecipient_kind_1059_req_rejected": true,
            "unrelated_own_inbox_empty": true,
            "out_of_fixture_write_rejected": true,
            "tested_sequential_authenticated_connections": SESSIONS,
            "relay_store": "in-memory, ephemeral",
            "relay_implementation": "fixed fixture-specific local WebSocket server; no relay-builder",
            "funds_moved": false,
            "lightning_channels_tested": false,
            "human_participants": 0,
            "limitations": "Bounded loopback fixture; not 200 simultaneous clients, a deployed bot, full relay authorization audit, independent identities, or censorship/metadata-privacy proof. No public promotion, following, or contact graph."
        }))
    };
    let ((), report) = tokio::try_join!(server, client)?;
    Ok(report)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    // Intentionally no configurable URLs, datasets, or arbitrary messages.
    if std::env::args_os().count() != 1 {
        eprintln!("No arguments accepted: fixed loopback-only experiment.");
        std::process::exit(2);
    }
    match timeout(RUN_DEADLINE, run()).await {
        Ok(Ok(report)) => println!("{}", report),
        Ok(Err(_)) => {
            // Avoid exporting ephemeral keys, event bodies or ciphertext on error.
            eprintln!("FAIL_LOCAL_WEBSOCKET_ROUNDTRIP (fixture check or local transport failed)");
            std::process::exit(1);
        }
        Err(_) => {
            eprintln!("FAIL_LOCAL_WEBSOCKET_ROUNDTRIP (bounded run timed out)");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_is_literal_loopback_only() -> Result<()> {
        assert_eq!(
            local_endpoint(&RelayUrl::parse("ws://127.0.0.1:12345")?)?,
            SocketAddr::from((Ipv4Addr::LOCALHOST, 12345))
        );
        for bad in [
            "ws://localhost:12345",
            "wss://127.0.0.1:12345",
            "ws://192.0.2.1:12345",
            "ws://127.0.0.1:12345/path",
            "ws://[::1]:12345",
        ] {
            assert!(local_endpoint(&RelayUrl::parse(bad)?).is_err());
        }
        Ok(())
    }

    #[test]
    fn fixture_auth_binds_challenge_identity_relay_and_time() -> Result<()> {
        let key = Keys::generate();
        let other = Keys::generate();
        let url = RelayUrl::parse("ws://127.0.0.1:12345/")?;
        let different_local_url = RelayUrl::parse("ws://127.0.0.1:12346/")?;
        let challenge = "fixed-test-challenge";
        let valid = EventBuilder::auth(challenge, url.clone()).sign_with_keys(&key)?;
        assert!(valid_fixture_auth(
            &valid,
            key.public_key(),
            challenge,
            &url
        ));
        assert!(!valid_fixture_auth(
            &valid,
            other.public_key(),
            challenge,
            &url
        ));
        assert!(!valid_fixture_auth(
            &valid,
            key.public_key(),
            "other-fixture-challenge",
            &url
        ));
        assert!(!valid_fixture_auth(
            &valid,
            key.public_key(),
            challenge,
            &different_local_url
        ));
        let stale = EventBuilder::auth(challenge, url.clone())
            .custom_created_at(Timestamp::from_secs(
                Timestamp::now().as_secs().saturating_sub(120),
            ))
            .sign_with_keys(&key)?;
        assert!(!valid_fixture_auth(
            &stale,
            key.public_key(),
            challenge,
            &url
        ));
        Ok(())
    }

    #[tokio::test(flavor = "current_thread")]
    async fn private_wire_fixture() -> Result<()> {
        let result = timeout(RUN_DEADLINE, run()).await??;
        assert_eq!(result["status"], "PASS_LOCAL_WEBSOCKET_ROUNDTRIP");
        assert_eq!(result["metadata_verified_by_readback"], PARTICIPANTS + 1);
        assert_eq!(result["availability_verified_by_readback"], CANDIDATES);
        assert_eq!(
            result["gift_wrap_envelopes_verified_by_readback"],
            GIFT_WRAPS
        );
        assert_eq!(result["actual_public_accounts_created"], 0);
        Ok(())
    }
}
