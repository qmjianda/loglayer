"""rg_process 统一子进程生命周期验收测试。"""

import os
import signal
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.bridge.bounded_input import BoundedInput
from loglayer.bridge.rg_process import RgProcess, RgProcessChain
from loglayer.rg_command import RipgrepError

SCRIPT = """
import os
import signal
import sys
import time

mode = sys.argv[1]
if mode == "lines":
    sys.stdout.write("1:alpha\\n2:beta\\n")
    sys.exit(int(sys.argv[2]) if len(sys.argv) > 2 else 0)
elif mode == "exit":
    sys.exit(int(sys.argv[2]))
elif mode == "stderr":
    sys.stderr.write("boom")
    sys.exit(2)
elif mode == "sleep":
    time.sleep(10)
elif mode == "sigpipe":
    signal.signal(signal.SIGPIPE, signal.SIG_DFL)
    os.kill(os.getpid(), signal.SIGPIPE)
elif mode == "echo-stdin":
    sys.stdout.write(sys.stdin.read())
"""


@pytest.fixture()
def fake_rg(tmp_path):
    script = tmp_path / "fake_rg.py"
    script.write_text(SCRIPT, encoding="utf-8")
    return [sys.executable, str(script)]


def test_rg_process_streams_and_allows_no_match(fake_rg):
    with RgProcess([*fake_rg, "lines", "1"], text=True) as rg:
        assert list(rg.stdout) == ["1:alpha\n", "2:beta\n"]
        assert rg.finish() == 1


def test_rg_process_raises_with_stderr(fake_rg):
    with RgProcess([*fake_rg, "stderr"], text=True) as rg:
        assert list(rg.stdout) == []
        with pytest.raises(RipgrepError) as exc:
            rg.finish()

    assert "boom" in str(exc.value)


def test_rg_process_cancel_terminates(fake_rg):
    with RgProcess([*fake_rg, "sleep"], text=True) as rg:
        assert rg.finish(cancelled=True, timeout=5) != 0
        assert rg.process.poll() is not None


def test_rg_process_timeout_kills(fake_rg):
    with RgProcess([*fake_rg, "sleep"], text=True) as rg:
        with pytest.raises(RuntimeError):
            rg.finish(timeout=0.2)
        assert rg.process.poll() is not None


def test_rg_process_bounded_input(fake_rg, tmp_path):
    path = tmp_path / "input.log"
    data = "alpha\nbeta\n"
    path.write_text(data, encoding="utf-8")
    with path.open("rb") as handle:
        bounded = BoundedInput(handle, end=len(data))
        with RgProcess([*fake_rg, "echo-stdin"], bounded_input=bounded) as rg:
            assert rg.stdout.read().decode("utf-8") == data
            assert rg.finish() == 0
        assert bounded.feeders == []


def test_rg_process_chain_pipes_output(fake_rg):
    with RgProcessChain(
        [[*fake_rg, "lines", "0"], [*fake_rg, "echo-stdin"]], text=True
    ) as chain:
        assert chain.stdout.read() == "1:alpha\n2:beta\n"
        assert chain.finish() == []


def test_rg_process_chain_allows_sigpipe(fake_rg):
    with RgProcessChain(
        [[*fake_rg, "sigpipe"], [*fake_rg, "echo-stdin"]], text=True
    ) as chain:
        chain.stdout.read()
        assert chain.finish(allow_sigpipe=True) == []

    with RgProcessChain(
        [[*fake_rg, "sigpipe"], [*fake_rg, "echo-stdin"]], text=True
    ) as chain:
        chain.stdout.read()
        with pytest.raises(RipgrepError):
            chain.finish(allow_sigpipe=False)


def test_rg_process_chain_failure_reports_stderr_and_cleans(fake_rg):
    with RgProcessChain(
        [[*fake_rg, "stderr"], [*fake_rg, "echo-stdin"]], text=True
    ) as chain:
        chain.stdout.read()
        with pytest.raises(RipgrepError) as exc:
            chain.finish(check=True)
        assert "boom" in str(exc.value)
        assert all(process.poll() is not None for process in chain.processes)


def test_rg_process_chain_check_false_returns_failures(fake_rg):
    with RgProcessChain(
        [[*fake_rg, "stderr"], [*fake_rg, "echo-stdin"]], text=True
    ) as chain:
        chain.stdout.read()
        failures = chain.finish(check=False)
        assert failures
        assert failures[0][0] == 2
        assert b"boom" in failures[0][1]


def test_sigpipe_constant_is_negative_thirteen():
    assert signal.SIGPIPE == 13
