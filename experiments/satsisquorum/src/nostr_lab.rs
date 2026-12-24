//! Cryptographic fixtures only. There is deliberately no relay, networking,
//! key export, public profile, external input, or arbitrary-message API here.
use futures_executor::block_on;
use nostr::nips::nip59::UnwrappedGift;
use nostr::prelude::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

pub type LabResult<T> = Result<T, Box<dyn Error + Send + Sync>>;
const POPULATION: usize = 200;
const SYNTHETIC: &str = "SatsIsquorum automated OFFLINE SYNTHETIC test fixture; not a human, account, or live relay profile";
const BOT_LABEL: &str = "SatsIsquorum (local synthetic coordinator)";

fn require(ok: bool, message: &'static str) -> LabResult<()> {
    if ok { Ok(()) } else { Err(message.into()) }
}

/// Test local NIP-01 signatures and a *bounded*, strictly synthetic set of
/// NIP-17 messages wrapped using upstream NIP-59/NIP-44 implementations.
/// The result contains only aggregate counters; no secret keys, public keys,
/// signatures, message bodies, ciphertexts or event IDs are persisted.
pub fn run() -> LabResult<Value> {
    block_on(run_local())
}

async fn run_local() -> LabResult<Value> {
    let participants: Vec<Keys> = (0..POPULATION).map(|_| Keys::generate()).collect();
    let bot = Keys::generate();
    let keys: BTreeSet<PublicKey> = participants
        .iter()
        .map(Keys::public_key)
        .chain(std::iter::once(bot.public_key()))
        .collect();
    require(keys.len() == POPULATION + 1, "duplicate ephemeral identity")?;

    let mut ids = BTreeSet::new();
    let mut metadata_count = 0;
    for (i, person) in participants.iter().enumerate() {
        let metadata = Metadata::new()
            .name(format!("SYNTHETIC-{:03}", i + 1))
            .about(SYNTHETIC);
        let event = EventBuilder::metadata(&metadata).sign_with_keys(person)?;
        event.verify()?;
        require(
            event.kind == Kind::Metadata && event.pubkey == person.public_key(),
            "metadata author/kind mismatch",
        )?;
        let body: Value = serde_json::from_str(&event.content)?;
        require(
            body["about"] == SYNTHETIC,
            "missing synthetic profile marker",
        )?;
        require(ids.insert(event.id), "duplicate fixture metadata ID")?;
        metadata_count += 1;
    }
    let bot_meta = Metadata::new().name(BOT_LABEL).about(SYNTHETIC);
    let bot_event = EventBuilder::metadata(&bot_meta).sign_with_keys(&bot)?;
    bot_event.verify()?;
    require(
        bot_event.kind == Kind::Metadata && bot_event.pubkey == bot.public_key(),
        "bot metadata mismatch",
    )?;
    let bot_body: Value = serde_json::from_str(&bot_event.content)?;
    require(
        bot_body["about"] == SYNTHETIC && bot_body["name"] == BOT_LABEL,
        "bot labeling mismatch",
    )?;
    require(ids.insert(bot_event.id), "duplicate bot metadata")?;

    // Four local signed test notes, not a population-wide posting workflow.
    let note_fixtures = [
        (
            &participants[0],
            "buyer test: synthetic delivery acknowledgement",
        ),
        (
            &participants[1],
            "seller test: synthetic evidence reference",
        ),
        (&participants[2], "juror test: synthetic availability"),
        (&bot, "coordinator test: synthetic case queued"),
    ];
    let mut note_count = 0;
    for (author, label) in note_fixtures {
        let note = EventBuilder::text_note(format!("OFFLINE SYNTHETIC #SatsIsfactory | {label}"))
            .tag(Tag::hashtag("SatsIsfactory"))
            .sign_with_keys(author)?;
        note.verify()?;
        require(
            note.kind == Kind::TextNote && note.pubkey == author.public_key(),
            "note author/kind mismatch",
        )?;
        require(
            note.tags.hashtags().any(|t| t == "satsisfactory"),
            "missing test hashtag",
        )?;
        require(ids.insert(note.id), "duplicate note ID")?;
        let mut changed = note.clone();
        changed.content.push_str(" [altered test fixture]");
        require(changed.verify().is_err(), "modified signed note accepted")?;
        note_count += 1;
    }

    // Two preselected test rosters from the 198 candidates. We validate
    // authenticated message transitions and parent/child IDs, not this
    // separate crate's eventual selection/verdict algorithm or fairness.
    let outsider = &participants[POPULATION - 1];
    let mut stats = CryptoStats::default();
    let mut selected = BTreeSet::new();
    let panels = [
        ("synthetic-order-50m", 2..9),
        ("synthetic-order-100m", 9..19),
    ];
    let mut previous_case_receipt = None;
    let mut cross_case_parent_rejections = 0;
    for (case_id, indexes) in panels {
        let ctx = FixtureContext {
            keys: &keys,
            outsider,
            case_id,
        };
        if let Some(other_case_receipt) = previous_case_receipt {
            require(
                roundtrip(
                    &ctx,
                    &mut stats,
                    &mut ids,
                    &participants[0],
                    &bot,
                    "WRONG_CASE_PARENT_FIXTURE",
                    Some(other_case_receipt),
                )
                .await
                .is_err(),
                "cross-case parent ID accepted",
            )?;
            cross_case_parent_rejections += 1;
        }
        let receipt = roundtrip(
            &ctx,
            &mut stats,
            &mut ids,
            &participants[0],
            &bot,
            "RECEIPT_ACK_FIXTURE",
            None,
        )
        .await?;
        previous_case_receipt = Some(receipt);
        let seller_ref = roundtrip(
            &ctx,
            &mut stats,
            &mut ids,
            &participants[1],
            &bot,
            "SELLER_RECEIPT_REFERENCE_FIXTURE",
            Some(receipt),
        )
        .await?;
        let _video_ref = roundtrip(
            &ctx,
            &mut stats,
            &mut ids,
            &participants[0],
            &bot,
            "BUYER_VIDEO_REFERENCE_FIXTURE",
            Some(seller_ref),
        )
        .await?;
        // Request candidate availability first. Only the known fixed test
        // roster members who acknowledge availability get invitations.
        let mut available = Vec::new();
        for i in indexes {
            let juror = &participants[i];
            require(
                (2..POPULATION - 1).contains(&i) && selected.insert(juror.public_key()),
                "invalid fixture juror roster",
            )?;
            let request = roundtrip(
                &ctx,
                &mut stats,
                &mut ids,
                &bot,
                juror,
                "AVAILABILITY_REQUEST",
                Some(seller_ref),
            )
            .await?;
            let response = roundtrip(
                &ctx,
                &mut stats,
                &mut ids,
                juror,
                &bot,
                "AVAILABILITY_ACK",
                Some(request),
            )
            .await?;
            available.push((juror, response));
        }
        for (juror, response) in available {
            let invitation = roundtrip(
                &ctx,
                &mut stats,
                &mut ids,
                &bot,
                juror,
                "JUROR_INVITATION_FIXTURE",
                Some(response),
            )
            .await?;
            let _ack = roundtrip(
                &ctx,
                &mut stats,
                &mut ids,
                juror,
                &bot,
                "JUROR_INVITATION_ACK_FIXTURE",
                Some(invitation),
            )
            .await?;
        }
    }
    require(selected.len() == 17, "wrong distinct fixture juror count")?;

    // Negative check: signed seal genuinely made by one key, inner rumor
    // falsely claims another author. This must not unwrap successfully.
    let forged =
        EventBuilder::private_msg_rumor(bot.public_key(), "OFFLINE SYNTHETIC wrong-author fixture")
            .build(participants[1].public_key());
    let forged_gift =
        EventBuilder::gift_wrap(&participants[0], &bot.public_key(), forged, []).await?;
    forged_gift.verify()?;
    require(
        matches!(
            UnwrappedGift::from_gift_wrap(&bot, &forged_gift).await,
            Err(nostr::nips::nip59::Error::SenderMismatch)
        ),
        "mismatched rumor author accepted",
    )?;

    require(
        stats.action_count("AVAILABILITY_REQUEST") == 17
            && stats.action_count("AVAILABILITY_ACK") == 17
            && stats.action_count("JUROR_INVITATION_FIXTURE") == 17
            && stats.action_count("JUROR_INVITATION_ACK_FIXTURE") == 17,
        "incomplete encrypted fixture exchanges",
    )?;
    Ok(json!({
        "status":"PASS_OFFLINE_NOSTR_CRYPTO_FIXTURES",
        "mode":"OFFLINE_SYNTHETIC",
        "participant_count":POPULATION,
        "distinct_public_key_identities":keys.len(),
        "coordinator_count":1,
        "coordinator_label":BOT_LABEL,
        "participant_metadata_verified":metadata_count,
        "coordinator_metadata_verified":true,
        "signed_local_notes_verified":note_count,
        "modified_notes_rejected":note_count,
        "candidate_count":POPULATION-2,
        "preselected_fixture_panels":[7,10],
        "distinct_fixture_jurors_acknowledged":selected.len(),
        "availability_requests_verified":stats.action_count("AVAILABILITY_REQUEST"),
        "availability_acknowledgements_verified":stats.action_count("AVAILABILITY_ACK"),
        "invitations_verified":stats.action_count("JUROR_INVITATION_FIXTURE"),
        "invitation_acknowledgements_verified":stats.action_count("JUROR_INVITATION_ACK_FIXTURE"),
        "receipt_and_evidence_reference_messages_verified":stats.action_count("RECEIPT_ACK_FIXTURE")
            +stats.action_count("SELLER_RECEIPT_REFERENCE_FIXTURE")+stats.action_count("BUYER_VIDEO_REFERENCE_FIXTURE"),
        "cross_case_parent_references_rejected":cross_case_parent_rejections,
        "private_inner_messages_verified":stats.rumor_ids.len(),
        "recipient_and_sender_gift_wraps_verified":stats.checked,
        "fresh_wrapper_identities_verified":stats.wrapper_keys.len(),
        "wrong_recipient_decryptions_rejected":stats.wrong_recipient_rejections,
        "modified_outer_events_rejected":stats.outer_mutation_rejections,
        "incorrect_expected_bodies_rejected":stats.exact_body_rejections,
        "incorrect_expected_authors_rejected":stats.author_rejections,
        "incorrect_expected_case_ids_rejected":stats.case_rejections,
        "incorrect_expected_recipient_tags_rejected":stats.recipient_tag_rejections,
        "mismatched_seal_rumor_author_rejected":true,
        "nip01":"local metadata and test note signatures verified",
        "nip17_nip59_nip44":"local encrypted recipient/sender copy round trips verified by pinned upstream library",
        "relay_delivery":"NOT_TESTED",
        "relay_auth_and_availability":"NOT_TESTED",
        "public_accounts_created":0,
        "public_events_published":0,
        "public_follows_created":0,
        "lightning_channels":"NOT_TESTED_IN_THIS_MODULE",
        "secret_or_raw_event_export":false,
        "limitations":"One local process controls all synthetic Keys. No independently operated humans, relay, live chat, delivery evidence, payment authority or economic proof. Fixed local fixture rosters exercise two encrypted exchanges, not random juror selection or authenticated linkage to the separate case-flow and channel modules. Encryption fixture is not a production private messenger audit."
    }))
}

#[derive(Default)]
struct CryptoStats {
    rumor_ids: BTreeSet<EventId>,
    verified_cases: BTreeMap<EventId, String>,
    actions: BTreeMap<String, usize>,
    wrapper_keys: BTreeSet<PublicKey>,
    checked: usize,
    wrong_recipient_rejections: usize,
    outer_mutation_rejections: usize,
    exact_body_rejections: usize,
    author_rejections: usize,
    case_rejections: usize,
    recipient_tag_rejections: usize,
}
impl CryptoStats {
    fn action_count(&self, action: &str) -> usize {
        self.actions.get(action).copied().unwrap_or_default()
    }
}
struct FixtureContext<'a> {
    keys: &'a BTreeSet<PublicKey>,
    outsider: &'a Keys,
    case_id: &'a str,
}

/// The case ID, parent message ID, and action are all inside the encrypted
/// body. A consumer validates precisely the expected context after decryption.
async fn roundtrip(
    ctx: &FixtureContext<'_>,
    stats: &mut CryptoStats,
    ids: &mut BTreeSet<EventId>,
    sender: &Keys,
    recipient: &Keys,
    action: &str,
    reply_to: Option<EventId>,
) -> LabResult<EventId> {
    require(
        sender.public_key() != recipient.public_key(),
        "self-targeted fixture",
    )?;
    if let Some(parent) = reply_to {
        require(
            stats.verified_cases.get(&parent).map(String::as_str) == Some(ctx.case_id),
            "unknown or cross-case parent message",
        )?;
    }
    let value = json!({"mode":"OFFLINE_SYNTHETIC","case_id":ctx.case_id,"action":action,
        "reply_to":reply_to.map(|id| id.to_hex())});
    let body = serde_json::to_string(&value)?;
    let mut wrong_case = value;
    wrong_case["case_id"] = json!("synthetic-wrong-case");
    let wrong_case_body = serde_json::to_string(&wrong_case)?;
    let mut rumor =
        EventBuilder::private_msg_rumor(recipient.public_key(), &body).build(sender.public_key());
    let rumor_id = rumor.id();
    require(
        stats.rumor_ids.insert(rumor_id),
        "duplicate inner message ID",
    )?;
    // Same inner kind-14 message and inner ID, independently sealed and
    // wrapped once to recipient and once to sender per NIP-17.
    for destination in [recipient, sender] {
        let gift =
            EventBuilder::gift_wrap(sender, &destination.public_key(), rumor.clone(), []).await?;
        require(
            !ctx.keys.contains(&gift.pubkey) && stats.wrapper_keys.insert(gift.pubkey),
            "non-fresh wrapping identity",
        )?;
        require(ids.insert(gift.id), "reused gift-wrap ID")?;
        let received = check_wrapped(
            destination,
            sender.public_key(),
            recipient.public_key(),
            &body,
            rumor_id,
            &gift,
        )
        .await?;
        require(received, "recipient/body/author binding failed")?;
        stats.checked += 1;
        // Non-recipient rejection is cryptographic, not merely a p-tag filter.
        require(
            UnwrappedGift::from_gift_wrap(ctx.outsider, &gift)
                .await
                .is_err(),
            "gift decrypts for unrelated key",
        )?;
        stats.wrong_recipient_rejections += 1;
        let mut changed = gift.clone();
        changed.content.push('A');
        require(changed.verify().is_err(), "tampered wrapper accepted")?;
        stats.outer_mutation_rejections += 1;
        require(
            !check_wrapped(
                destination,
                sender.public_key(),
                recipient.public_key(),
                "wrong body",
                rumor_id,
                &gift,
            )
            .await?,
            "incorrect expected body accepted",
        )?;
        stats.exact_body_rejections += 1;
        require(
            !check_wrapped(
                destination,
                ctx.outsider.public_key(),
                recipient.public_key(),
                &body,
                rumor_id,
                &gift,
            )
            .await?,
            "incorrect expected sender accepted",
        )?;
        stats.author_rejections += 1;
        require(
            !check_wrapped(
                destination,
                sender.public_key(),
                recipient.public_key(),
                &wrong_case_body,
                rumor_id,
                &gift,
            )
            .await?,
            "incorrect expected case accepted",
        )?;
        stats.case_rejections += 1;
        require(
            !check_wrapped(
                destination,
                sender.public_key(),
                ctx.outsider.public_key(),
                &body,
                rumor_id,
                &gift,
            )
            .await?,
            "incorrect expected recipient tag accepted",
        )?;
        stats.recipient_tag_rejections += 1;
    }
    require(
        stats
            .verified_cases
            .insert(rumor_id, ctx.case_id.to_owned())
            .is_none(),
        "duplicate verified message",
    )?;
    *stats.actions.entry(action.to_owned()).or_default() += 1;
    Ok(rumor_id)
}

async fn check_wrapped(
    destination: &Keys,
    author: PublicKey,
    intended_recipient: PublicKey,
    expected_body: &str,
    expected_id: EventId,
    gift: &Event,
) -> LabResult<bool> {
    // Upstream unwrap verifies the inner seal. Verify the outer event as
    // well, because this pinned v0.44.8 helper doesn't independently validate it.
    gift.verify()?;
    if gift.kind != Kind::GiftWrap
        || gift.tags.public_keys().copied().collect::<Vec<_>>() != [destination.public_key()]
    {
        return Ok(false);
    }
    let unwrapped = UnwrappedGift::from_gift_wrap(destination, gift).await?;
    unwrapped.rumor.verify_id()?;
    Ok(unwrapped.sender == author
        && unwrapped.rumor.pubkey == author
        && unwrapped.rumor.kind == Kind::PrivateDirectMessage
        && unwrapped.rumor.id == Some(expected_id)
        && unwrapped.rumor.content == expected_body
        && unwrapped
            .rumor
            .tags
            .public_keys()
            .copied()
            .collect::<Vec<_>>()
            == [intended_recipient])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_population_and_private_message_crypto() -> LabResult<()> {
        let r = run()?;
        assert_eq!(r["status"], "PASS_OFFLINE_NOSTR_CRYPTO_FIXTURES");
        assert_eq!(r["participant_metadata_verified"], 200);
        assert_eq!(r["distinct_public_key_identities"], 201);
        assert_eq!(r["coordinator_metadata_verified"], true);
        assert_eq!(r["signed_local_notes_verified"], 4);
        assert_eq!(r["modified_notes_rejected"], 4);
        assert_eq!(r["private_inner_messages_verified"], 74);
        assert_eq!(r["preselected_fixture_panels"], json!([7, 10]));
        assert_eq!(r["distinct_fixture_jurors_acknowledged"], 17);
        assert_eq!(r["cross_case_parent_references_rejected"], 1);
        assert_eq!(r["availability_requests_verified"], 17);
        assert_eq!(r["availability_acknowledgements_verified"], 17);
        assert_eq!(r["invitations_verified"], 17);
        assert_eq!(r["invitation_acknowledgements_verified"], 17);
        assert_eq!(r["recipient_and_sender_gift_wraps_verified"], 148);
        assert_eq!(r["fresh_wrapper_identities_verified"], 148);
        assert_eq!(r["wrong_recipient_decryptions_rejected"], 148);
        assert_eq!(r["modified_outer_events_rejected"], 148);
        assert_eq!(r["incorrect_expected_bodies_rejected"], 148);
        assert_eq!(r["incorrect_expected_authors_rejected"], 148);
        assert_eq!(r["incorrect_expected_case_ids_rejected"], 148);
        assert_eq!(r["incorrect_expected_recipient_tags_rejected"], 148);
        assert_eq!(r["mismatched_seal_rumor_author_rejected"], true);
        assert_eq!(r["public_events_published"], 0);
        assert_eq!(r["secret_or_raw_event_export"], false);
        assert_eq!(r["relay_delivery"], "NOT_TESTED");
        Ok(())
    }
}
