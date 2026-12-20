"""Offline validation harness contracts. No Docker calls or real network tests."""
import importlib.util
import io
from pathlib import Path
import tarfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("rootless_validation", ROOT / "scripts/validate-rootless.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


class HarnessTests(unittest.TestCase):
    def test_wrapper_has_fixed_allowlist_and_ignores_remote_args(self):
        source = (ROOT/"session.sh").read_text()
        new = m.wrapper(source)
        self.assertEqual(new.count('/usr/local/bin/fail2play --game "$game"'), 2)
        self.assertNotIn("SSH_ORIGINAL_COMMAND", new)
        self.assertIn("*) exit 1", new)
        self.assertIn("|".join(m.GAMES), new)
        self.assertEqual(set(m.GAMES), {line for line in (ROOT/"rotation.conf").read_text().splitlines()
                                         if line and not line.startswith("#")})
        with self.assertRaises(RuntimeError):
            m.wrapper(source.replace("/usr/local/bin/fail2play", "/bin/sh"))

    def test_fixture_contains_only_executable_root_owned_wrapper(self):
        with tarfile.open(fileobj=io.BytesIO(m.fixture_tar((ROOT/"session.sh").read_text()))) as archive:
            self.assertEqual(archive.getnames(), ["fail2play-session"])
            item = archive.getmembers()[0]
            self.assertEqual((item.uid,item.gid,item.mode),(0,0,0o755))
            self.assertTrue(item.isfile())

    def test_project_requires_unique_private_volumes(self):
        project = "fail2play-validation-0123456789ab"
        host = dict(Privileged=False, NetworkMode=project+"_default", ReadonlyRootfs=True,
                    Runtime="runc", CapDrop=["ALL"], CapAdd=sorted(m.deploy.CAPS),
                    SecurityOpt=["no-new-privileges:true"], NanoCpus=2200000000,
                    Memory=134217728, MemorySwap=134217728, PidsLimit=64,
                    RestartPolicy={"Name":"no"},PortBindings={"2222/tcp":[{"HostIp":"127.0.0.1","HostPort":"2222"}]})
        mounts=[{"Type":"volume","Destination":"/data","Name":project+"_scores"},
                {"Type":"volume","Destination":"/var/lib/fail2play/hostkeys","Name":project+"_host-keys"}]
        info={"HostConfig":host,"Mounts":mounts}
        m.deploy.validate_container(info,"2.20","runc",validation_project=project)
        for bad in ("fail2play-rootless", "fail2play-validation-../"):
            with self.assertRaises(RuntimeError):
                m.deploy.validate_container(info,"2.20","runc",validation_project=bad)
        mounts[0]["Name"]="fail2play-rootless_scores"
        with self.assertRaises(RuntimeError):
            m.deploy.validate_container(info,"2.20","runc",validation_project=project)

    def test_cpu_budget_and_measurement(self):
        self.assertEqual(m.slice_quota("220000 100000",22),2.2)
        for bad in ("max 100000","221000 100000","0 100000","10000 0"):
            with self.assertRaises(RuntimeError):
                m.slice_quota(bad,22)
        samples=[dict(time=10,cpu_usec=200000,throttled=1,memory_bytes=64,tasks=5),
                 dict(time=12,cpu_usec=4200000,throttled=3,memory_bytes=96,tasks=9)]
        report=m.summarize(samples,20)
        self.assertEqual(report["slice_host_cpu_percent"],10)
        self.assertEqual(report["sampled_peak_memory_bytes"],96)
        self.assertEqual(report["sampled_peak_tasks"],9)
        self.assertEqual(report["slice_throttled_periods"],2)
        with self.assertRaises(RuntimeError):
            m.summarize(samples[::-1],20)

    def test_ssh_is_pinned_and_peer_is_explicit(self):
        cmd=m.ssh_base("/tmp/pinned",True)
        self.assertIn("StrictHostKeyChecking=yes",cmd)
        self.assertIn("UserKnownHostsFile=/tmp/pinned",cmd)
        self.assertIn("-tt",cmd)
        for value in ("localhost,42","0.0.0.0,42","::1,42","192.0.2.1,0","192.0.2.1"):
            with self.assertRaises(m.argparse.ArgumentTypeError):
                m.peer_arg(value)
        self.assertEqual(str(m.peer_arg("2001:db8::1,12345")[0]),"2001:db8::1")


if __name__=="__main__":
    unittest.main()
