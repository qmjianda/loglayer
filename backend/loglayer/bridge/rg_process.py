"""ripgrep 子进程生命周期统一封装。

- RgProcess：单进程（搜索、级别统计、工作区搜索）。
- RgProcessChain：多段管线（过滤/统计）。

调用方保留自己的 stdout 解析循环；本模块只负责 spawn、bounded input、
stderr、超时、退出码、取消与清理。
"""

from __future__ import annotations

import subprocess
from typing import Optional, Sequence

from loglayer.rg_command import raise_for_returncode

from .utils import get_creationflags

PIPE_OK = (0, 1)
SIGPIPE_OK = (0, 1, -13, 141)


class RgProcess:
    """单个 ripgrep 进程的上下文管理器。"""

    def __init__(
        self,
        command: Sequence[str],
        *,
        bounded_input=None,
        stderr: int = subprocess.PIPE,
        text: bool = False,
        encoding: Optional[str] = None,
        errors: Optional[str] = None,
        bufsize: int = -1,
        creationflags: Optional[int] = None,
    ):
        self.command = list(command)
        self.bounded_input = bounded_input
        self.stderr = stderr
        self.text = text
        self.encoding = encoding
        self.errors = errors
        self.bufsize = bufsize
        self.creationflags = (
            get_creationflags() if creationflags is None else creationflags
        )
        self.process: Optional[subprocess.Popen] = None
        self.last_stderr = b""
        self._finished = False
        self._bounded_finished = False

    def __enter__(self) -> "RgProcess":
        options = {
            "stdout": subprocess.PIPE,
            "stderr": self.stderr,
            "text": self.text,
            "bufsize": self.bufsize,
            "creationflags": self.creationflags,
        }
        if self.encoding is not None:
            options["encoding"] = self.encoding
        if self.errors is not None:
            options["errors"] = self.errors
        start = self.bounded_input.start if self.bounded_input is not None else subprocess.Popen
        self.process = start(self.command, **options)
        return self

    @property
    def stdout(self):
        return self.process.stdout if self.process is not None else None

    @property
    def returncode(self) -> int:
        if self.process is None:
            return 0
        return getattr(self.process, "returncode", 0) or 0

    def finish(
        self,
        *,
        allow_sigpipe: bool = False,
        timeout: float = 5,
        check: bool = True,
        cancelled: bool = False,
        context: str = "ripgrep",
    ) -> int:
        if self.process is None or self._finished:
            return self.returncode
        self._finished = True

        if cancelled:
            self._terminate(timeout)
            self._read_stderr()
            self._finish_bounded()
            return self.returncode

        try:
            self.process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            self._kill()
            self.process.wait()
            self._read_stderr()
            self._finish_bounded()
            if check:
                raise RuntimeError("ripgrep process did not exit after stdout closed")
            return self.returncode

        self._read_stderr()
        self._finish_bounded()
        returncode = self.returncode
        allowed = SIGPIPE_OK if allow_sigpipe else PIPE_OK
        if check and returncode not in allowed:
            raise_for_returncode(returncode, self.last_stderr, context)
        return returncode

    def _read_stderr(self) -> None:
        if self.process is None:
            return
        stderr = getattr(self.process, "stderr", None)
        if stderr is None:
            return
        try:
            self.last_stderr = stderr.read() or b""
        except Exception:
            pass

    def _finish_bounded(self) -> None:
        if self.bounded_input is None or self._bounded_finished:
            return
        self._bounded_finished = True
        self.bounded_input.finish()

    def _terminate(self, timeout: float = 2) -> None:
        if self.process is None or self.process.poll() is not None:
            return
        try:
            self.process.terminate()
            self.process.wait(timeout=timeout)
        except Exception:
            self._kill()

    def _kill(self) -> None:
        if self.process is None or self.process.poll() is not None:
            return
        try:
            self.process.kill()
        except Exception:
            pass

    def __exit__(self, exc_type, exc, tb) -> bool:
        if self.process is not None and self.process.poll() is None:
            self._terminate(2)
        if self.bounded_input is not None and not self._bounded_finished:
            try:
                self._finish_bounded()
            except OSError:
                if exc_type is None:
                    raise
        return False


class RgProcessChain:
    """多段 ripgrep 管线的上下文管理器。"""

    def __init__(
        self,
        commands: Sequence[Sequence[str]],
        *,
        bounded_input=None,
        stderr: int = subprocess.PIPE,
        bufsize: int = -1,
        text: bool = False,
        encoding: Optional[str] = None,
        errors: Optional[str] = None,
        creationflags: Optional[int] = None,
    ):
        self.commands = [list(command) for command in commands]
        self.bounded_input = bounded_input
        self.stderr = stderr
        self.bufsize = bufsize
        self.text = text
        self.encoding = encoding
        self.errors = errors
        self.creationflags = (
            get_creationflags() if creationflags is None else creationflags
        )
        self.processes: list[subprocess.Popen] = []
        self.failures: list[tuple[int, bytes | str]] = []
        self._finished = False
        self._bounded_finished = False

    def __enter__(self) -> "RgProcessChain":
        try:
            last_stdout = None
            last_index = len(self.commands) - 1
            for i, command in enumerate(self.commands):
                options = {
                    "stdout": subprocess.PIPE,
                    "stderr": self.stderr,
                    "bufsize": self.bufsize,
                    "creationflags": self.creationflags,
                }
                if i == last_index:
                    options["text"] = self.text
                    if self.encoding is not None:
                        options["encoding"] = self.encoding
                    if self.errors is not None:
                        options["errors"] = self.errors

                if i == 0 and self.bounded_input is not None:
                    process = self.bounded_input.start(command, **options)
                else:
                    process = subprocess.Popen(
                        command,
                        stdin=last_stdout if i > 0 else None,
                        **options,
                    )
                self.processes.append(process)
                if i > 0 and last_stdout is not None:
                    last_stdout.close()
                last_stdout = process.stdout
            return self
        except Exception:
            for process in reversed(self.processes):
                if process.poll() is None:
                    self._terminate(process, 2)
            if self.bounded_input is not None and not self._bounded_finished:
                try:
                    self._finish_bounded()
                except OSError:
                    pass
            raise

    @property
    def stdout(self):
        return self.processes[-1].stdout if self.processes else None

    def finish(
        self,
        *,
        allow_sigpipe: bool = True,
        timeout: float = 5,
        check: bool = True,
        cancelled: bool = False,
        context: str = "ripgrep",
    ) -> list[tuple[int, bytes | str]]:
        if self._finished:
            return self.failures
        self._finished = True

        if cancelled:
            for process in reversed(self.processes):
                self._terminate(process, timeout)

        failures: list[tuple[int, bytes | str]] = []
        allowed = SIGPIPE_OK if allow_sigpipe else PIPE_OK
        for process in reversed(self.processes):
            try:
                process.wait(timeout=timeout)
            except subprocess.TimeoutExpired:
                try:
                    process.kill()
                    process.wait()
                except Exception:
                    pass
                failures.append(
                    (2, b"ripgrep process did not exit after stdout closed")
                )
                continue
            returncode = getattr(process, "returncode", 0) or 0
            if returncode in allowed:
                continue
            stderr: bytes | str = b""
            stderr_stream = getattr(process, "stderr", None)
            if stderr_stream is not None:
                try:
                    stderr = stderr_stream.read() or b""
                except Exception:
                    pass
            failures.append((returncode, stderr))

        self.failures = failures
        self._finish_bounded()
        if check and not cancelled and failures:
            raise_for_returncode(failures[0][0], failures[0][1], context)
        return failures

    def _finish_bounded(self) -> None:
        if self.bounded_input is None or self._bounded_finished:
            return
        self._bounded_finished = True
        self.bounded_input.finish()

    def _terminate(self, process: subprocess.Popen, timeout: float) -> None:
        if process.poll() is not None:
            return
        try:
            process.terminate()
            process.wait(timeout=timeout)
        except Exception:
            try:
                process.kill()
            except Exception:
                pass

    def __exit__(self, exc_type, exc, tb) -> bool:
        for process in reversed(self.processes):
            if process.poll() is None:
                self._terminate(process, 2)
        if self.bounded_input is not None and not self._bounded_finished:
            try:
                self._finish_bounded()
            except OSError:
                if exc_type is None:
                    raise
        return False
