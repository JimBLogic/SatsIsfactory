"""Bounded scoped graph and transport controls (no Docker, no network)."""
import copy
import unittest
from unittest.mock import patch

from scripts import independent_jurors as j
from test_independent_jurors import config_model, keys, graph


class JurorTopologyScopeTests(unittest.TestCase):
    def test_ten_jurors_and_restore_exception(self):
        names = ('JURORS', 'NODES', 'IMAGES', 'PAIRS', 'AMOUNT', 'CHANNELS',
                 'WALLET_FUNDING', 'TOTAL_FUNDING_SAT', 'COMPOSE_FILE')
        old = {name: getattr(j, name) for name in names}
        with self.assertRaises(RuntimeError):
            with j.topology_scope(10, 10_000):
                self.assertEqual(len(j.JURORS), 10)
                self.assertEqual(j.JURORS[-1], 'juror10')
                self.assertEqual(len(j.NODES), 12)
                self.assertEqual(len(j.IMAGES), 13)
                self.assertEqual(len(j.PAIRS), 11)
                self.assertEqual(j.COMPOSE_FILE.name, 'compose.jurors-10.yaml')
                self.assertEqual(j.TOTAL_FUNDING_SAT, 1_100_000)
                self.assertEqual(j.WALLET_FUNDING[-1], ('router', '0.0008', 10))
                self.assertEqual(j.plan()['total_payment_sat'], 100_000)
                raise RuntimeError('synthetic stop')
        for name, value in old.items():
            self.assertIs(getattr(j, name), value)
        self.assertEqual(j.plan()['total_payment_sat'], 70_000)

    def test_50m_profile_uses_exact_per_recipient_budget(self):
        with j.topology_scope(7, 7_142):
            self.assertEqual(j.AMOUNT, 7_142)
            self.assertEqual(j.plan()['total_payment_sat'], 49_994)
            self.assertEqual(j.TOTAL_FUNDING_SAT, 860_000)
            self.assertEqual(j.COMPOSE_FILE.name, 'compose.jurors.yaml')
            self.assertEqual(len(j.NODES), 9)
            self.assertEqual(len(j.PAIRS), 8)
        self.assertEqual(j.AMOUNT, 10_000)

    def test_no_arbitrary_profiles_or_nested_scopes(self):
        for size, amount in ((0, 10_000), (8, 10_000), (10, 10_001),
                             (7, 100_000), (7.0, 7_142), (7, True), (7, 7_142.0)):
            with self.subTest(size=size, amount=amount):
                with self.assertRaises(j.JurorLabError):
                    with j.topology_scope(size, amount):
                        self.fail('unexpected profile accepted')
        with j.topology_scope(10, 10_000):
            with self.assertRaises(j.JurorLabError):
                with j.topology_scope(7, 7_142):
                    self.fail('unexpected nested scope')
            self.assertEqual(len(j.JURORS), 10)
        self.assertEqual(len(j.JURORS), 7)

    def test_ten_juror_configuration_rejects_missing_or_foreign_volumes_and_nodes(self):
        with j.topology_scope(10, 10_000):
            config = config_model()
            j.verify_config(config)
            for mutate in (
                lambda c: c['services'].pop('juror10'),
                lambda c: c['services']['juror08'].update(ports=['9735:9735']),
                lambda c: c['services']['juror09']['command'].append('--bitcoin.mainnet'),
                lambda c: c['volumes']['juror10-data'].update(name='other_juror10-data'),
                lambda c: c['services']['juror10']['volumes'][0].update(source='juror09-data'),
            ):
                broken = copy.deepcopy(config)
                mutate(broken)
                with self.assertRaises(j.JurorLabError):
                    j.verify_config(broken)
        with self.assertRaises(j.JurorLabError):
            j.verify_config(config)

    def test_ten_juror_graph_and_distinct_nodes(self):
        with j.topology_scope(10, 10_000):
            k = keys()
            infos = {n: {'identity_pubkey': key} for n, key in k.items()}
            self.assertEqual(j.keys_from_infos(infos), k)
            infos['juror10'] = infos['juror09']
            with self.assertRaises(j.JurorLabError):
                j.keys_from_infos(infos)
            rows = graph(k)
            mapping = j.channel_map(k, rows)
            self.assertEqual(len(mapping), 11)
            j.liquidity(mapping)
            # Payer path has enough for seven rewards, but not ten.
            rows['buyer'][0]['local_balance'] = '90000'
            rows['router'][0]['remote_balance'] = '90000'
            with self.assertRaises(j.JurorLabError):
                j.liquidity(j.channel_map(k, rows))

    def test_ten_juror_payment_evidence_rejects_wrong_last_receiver(self):
        with j.topology_scope(10, 10_000):
            k = keys()
            h = 'a' * 64
            recv = {'state': 'SETTLED', 'amt_paid_sat': '10000'}
            pay = {'payment_hash': h, 'status': 'SUCCEEDED', 'value_sat': '10000',
                   'fee_sat': '1', 'fee_msat': '1000', 'htlcs': [{'status': 'SUCCEEDED',
                   'route': {'hops': [{'pub_key': k['router']}, {'pub_key': k['juror10']}]}}]}
            with patch.object(j, 'lj', side_effect=[recv, {'payments': [pay]}]):
                self.assertEqual(j.payment_evidence('juror10', h, k)['recipient_pubkey'], k['juror10'])
            pay['htlcs'][0]['route']['hops'][-1]['pub_key'] = k['juror09']
            with patch.object(j, 'lj', side_effect=[recv, {'payments': [pay]}]):
                with self.assertRaises(j.JurorLabError):
                    j.payment_evidence('juror10', h, k)


if __name__ == '__main__':
    unittest.main()
