"""为现有 ripgrep 管线提供固定 EOF 的流式输入，不复制整份日志。"""

import subprocess
import threading


class BoundedInput:
    def __init__(self, handle, end: int, start: int = 0):
        self.handle = handle
        self.begin = start
        self.end = end
        self.feeders = []
        self.errors = []

    def start(self, command, **options):
        process = subprocess.Popen(command, stdin=subprocess.PIPE, **options)

        def feed():
            try:
                self.handle.seek(self.begin)
                remaining = self.end - self.begin
                while remaining:
                    chunk = self.handle.read(min(remaining, 1024 * 1024))
                    if not chunk:
                        raise OSError("File shortened while feeding analysis")
                    process.stdin.write(chunk)
                    remaining -= len(chunk)
            except BrokenPipeError:
                pass  # rg may stop reading, e.g. an invalid query or binary input.
            except Exception as error:
                self.errors.append(error)
            finally:
                try:
                    process.stdin.close()
                except BrokenPipeError:
                    pass

        feeder = threading.Thread(target=feed, daemon=True)
        feeder.start()
        self.feeders.append(feeder)
        return process

    def finish(self):
        for feeder in self.feeders:
            feeder.join()
        self.feeders.clear()
        errors, self.errors = self.errors, []
        if errors:
            raise OSError(str(errors[0]))
