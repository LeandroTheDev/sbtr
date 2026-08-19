import os
import sys
from pathlib import Path


def _app_base_dir() -> Path:
    if getattr(sys, "frozen", False):
        return Path(sys.executable).resolve().parent
    return Path(__file__).resolve().parent


base_dir = _app_base_dir()
data_dir = base_dir / "data"
cache_dir = base_dir / "cache"
config_dir = base_dir / "config"
packages_dir = base_dir / "packages"

for d in (data_dir, cache_dir, config_dir, packages_dir):
    d.mkdir(parents=True, exist_ok=True)

os.environ.setdefault("XDG_DATA_HOME", str(data_dir))
os.environ.setdefault("XDG_CACHE_HOME", str(cache_dir))
os.environ.setdefault("XDG_CONFIG_HOME", str(config_dir))
os.environ.setdefault("ARGOS_PACKAGES_DIR", str(packages_dir))

try:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

from libretranslate.main import main

if __name__ == "__main__":
    main()
