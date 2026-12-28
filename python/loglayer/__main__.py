"""允许 `python -m loglayer` 调用启动器。"""

import sys

from .cli import main

if __name__ == "__main__":
    raise SystemExit(main())
