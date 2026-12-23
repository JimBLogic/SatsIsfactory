import os
import unittest
from unittest.mock import patch
from scripts import lab


class DockerGuardTests(unittest.TestCase):
    def test_local_unix_and_windows_named_pipe(self):
        for endpoint in ('"unix:///var/run/docker.sock"','"npipe:////./pipe/docker_engine"'):
            with patch.dict(os.environ,{},clear=True),patch.object(lab,"run",return_value=endpoint):
                lab.guard_local_docker()

    def test_tcp_ssh_unc_and_invalid(self):
        for endpoint in ('"tcp://127.0.0.1:2375"','"ssh://host"','"npipe://remote/pipe/docker_engine"', 'false', 'invalid'):
            with patch.dict(os.environ,{},clear=True),patch.object(lab,"run",return_value=endpoint):
                with self.assertRaises(lab.LabError): lab.guard_local_docker()

    def test_environment_override(self):
        with patch.dict(os.environ,{"DOCKER_HOST":"tcp://example.invalid:2375"},clear=True),patch.object(lab,"run",side_effect=AssertionError):
            with self.assertRaises(lab.LabError): lab.guard_local_docker()

    def test_stop_fails_before_compose(self):
        with patch.object(lab,"guard_local_docker",side_effect=lab.LabError("remote")),patch.object(lab,"dc",side_effect=AssertionError):
            with self.assertRaises(lab.LabError): lab.stop()
