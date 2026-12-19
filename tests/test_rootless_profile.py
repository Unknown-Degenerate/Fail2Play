"""Offline contracts. These do not claim Docker, nftables or gVisor execution."""
import importlib.util
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("rootless", ROOT / "scripts/rootless-deploy.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


class RootlessTest(unittest.TestCase):
    def good_info(self):
        return {"SecurityOptions": ["name=seccomp,profile=builtin", "name=rootless"],
                "CgroupVersion": "2", "CgroupDriver": "systemd", "Runtimes": {"runc": {}}}

    def test_refuse_rootful_and_non_delegated_cgroups(self):
        good = self.good_info()
        m.validate_engine(good, "runc")
        for patch in ({"SecurityOptions": ["name=seccomp"]},
                      {"CgroupVersion": "1"}, {"CgroupDriver": "cgroupfs"}):
            with self.assertRaises(RuntimeError):
                m.validate_engine({**good, **patch}, "runc")

    def test_no_gvisor_fallback(self):
        with self.assertRaises(RuntimeError):
            m.validate_engine(self.good_info(), "runsc")
        self.assertNotEqual(m.compose_args("runc"), m.compose_args("runsc"))

    def test_cpu_is_ten_percent_of_host(self):
        self.assertEqual(m.quota(22), "2.20")
        self.assertEqual(m.quota(8), "0.80")
        self.assertEqual(m.quota(1), "0.10")

    def test_limits_need_actual_cgroup_values(self):
        m.validate_cgroup("220000 100000", "134217728", "64", "2.20")
        for vals in (("max 100000", "134217728", "64"),
                     ("230000 100000", "134217728", "64"),
                     ("220000 100000", "max", "64"),
                     ("220000 100000", "134217728", "max")):
            with self.assertRaises(RuntimeError):
                m.validate_cgroup(*vals, "2.20")

    def test_inspection_refuses_privilege_and_public_ingress(self):
        host = dict(Privileged=False, NetworkMode="fail2play-rootless_default",
                    ReadonlyRootfs=True, Runtime="runc", CapDrop=["ALL"],
                    SecurityOpt=["no-new-privileges:true"], NanoCpus=2200000000,
                    Memory=134217728, MemorySwap=134217728, PidsLimit=64,
                    CapAdd=sorted(m.CAPS), RestartPolicy={"Name":"no"},
                    PortBindings={"2222/tcp": [{"HostIp":"127.0.0.1","HostPort":"2222"}]})
        mounts = [{"Type":"volume","Destination":"/data","Name":"fail2play-rootless_scores"},
                  {"Type":"volume","Destination":"/var/lib/fail2play/hostkeys","Name":"fail2play-rootless_host-keys"}]
        m.validate_container({"HostConfig": host, "Mounts":mounts}, "2.20", "runc")
        for bad in ({"Privileged": True}, {"NetworkMode":"host"}, {"CapDrop":[]},
                    {"PortBindings":{"2222/tcp":[{"HostIp":"0.0.0.0","HostPort":"2222"}]}},
                    {"Runtime":"runc-unknown"}, {"MemorySwap":0},
                    {"CapAdd":["SYS_ADMIN"]}, {"SecurityOpt":["no-new-privileges:true","seccomp=unconfined"]}):
            with self.assertRaises(RuntimeError):
                m.validate_container({"HostConfig": {**host, **bad}, "Mounts":mounts}, "2.20", "runc")
        with self.assertRaises(RuntimeError):
            m.validate_container({"HostConfig":host, "Mounts":[{"Type":"bind"}]}, "2.20", "runc")

    def test_profile_is_standalone_and_no_automatic_restart(self):
        text=(ROOT/"compose.rootless.yaml").read_text()
        for literal in ('"127.0.0.1:2222:2222"', 'read_only: true',
                        'restart: "no"', 'mem_limit: 128m', 'pids_limit: 64',
                        'host-keys:/var/lib/fail2play/hostkeys', 'no-new-privileges:true'):
            self.assertIn(literal,text)
        for forbidden in ('privileged: true', 'network_mode: host', '/var/run/docker.sock',
                          'seccomp:unconfined', 'block-tarpit_high-scores'):
            self.assertNotIn(forbidden,text)


if __name__ == "__main__":
    unittest.main()
