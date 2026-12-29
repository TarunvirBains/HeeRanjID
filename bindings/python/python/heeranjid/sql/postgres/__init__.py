"""Postgres SQL, loaded from bundled .sql files at import time.

Misdated RanjIds before 0.6.0
=============================

Up to 0.5, the PostgreSQL generators rounded a quotient when they split a large
timestamp, and issued some RanjIds with a wrong timestamp, most of them dated
into the future. The corrected generators get to those timestamps later and then
issue the same IDs a second time.

* A new database has nothing to check. Neither has one that only used microsecond
  precision without a ``ranj_epoch_offset``, or no RanjIds.
* For any other existing database, follow the guide first. It has the affected
  settings and the steps:
  https://github.com/TarunvirBains/HeeRanjID/blob/main/docs/migrations/misdated-ranjids.md

The constants ``GENERATE_RANJID`` and ``CONFIGURE`` install these generators. They
became the functions :func:`generate_ranjid_sql` and :func:`configure_sql`, which
ask you to confirm that you did this. ``INSTALL`` is a ``psql`` script for a checkout
of the SQL repository. It stops by itself if it finds the old generators.
"""

from importlib import resources
from typing import TYPE_CHECKING, Literal

_pkg = resources.files(__package__)

try:
    SCHEMA = _pkg.joinpath("schema.sql").read_text(encoding="utf-8")
    SEED = _pkg.joinpath("seed.sql").read_text(encoding="utf-8")
    INSTALL = _pkg.joinpath("install.sql").read_text(encoding="utf-8")
    SESSION = _pkg.joinpath("session.sql").read_text(encoding="utf-8")
    GENERATE_HEERID = _pkg.joinpath("generate_heerid.sql").read_text(encoding="utf-8")
    _GENERATE_RANJID = _pkg.joinpath("generate_ranjid.sql").read_text(encoding="utf-8")
    _CONFIGURE = _pkg.joinpath("configure.sql").read_text(encoding="utf-8")
except FileNotFoundError:
    raise FileNotFoundError(
        "SQL files not found in heeranjid.sql.postgres. "
        "Build with 'make dev' or 'make build' to copy SQL files from the sql/ submodule."
    )

_GUIDE = "https://github.com/TarunvirBains/HeeRanjID/blob/main/docs/migrations/misdated-ranjids.md"


def _require_check(function: str, earlier_ranjids_checked: bool) -> None:
    if earlier_ranjids_checked is not True:
        raise ValueError(
            f"{function} needs earlier_ranjids_checked=True. Before 0.6.0, PostgreSQL could issue "
            "RanjIds with a wrong timestamp, and the corrected generators can issue those IDs a "
            f"second time. Read this before you upgrade an existing database: {_GUIDE}"
        )


def generate_ranjid_sql(*, earlier_ranjids_checked: Literal[True]) -> str:
    """Return the SQL of ``generate_ranjid()`` and ``generate_ranjids()``.

    Replaces the constant ``GENERATE_RANJID`` of 0.5. Pass
    ``earlier_ranjids_checked=True`` for a new database, or once you have checked
    the RanjIds of an existing one as the module docstring describes.

    Raises:
        ValueError: ``earlier_ranjids_checked`` is not ``True``.
    """
    _require_check("generate_ranjid_sql()", earlier_ranjids_checked)
    return _GENERATE_RANJID


def configure_sql(*, earlier_ranjids_checked: Literal[True]) -> str:
    """Return the SQL of ``heer_configure()``, which installs the generators for
    the epoch and precision in ``heer_config``.

    Replaces the constant ``CONFIGURE`` of 0.5. Pass
    ``earlier_ranjids_checked=True`` for a new database, or once you have checked
    the RanjIds of an existing one as the module docstring describes.

    Raises:
        ValueError: ``earlier_ranjids_checked`` is not ``True``.
    """
    _require_check("configure_sql()", earlier_ranjids_checked)
    return _CONFIGURE


# Hidden from type checkers, so that they report the old names too.
if not TYPE_CHECKING:

    def __getattr__(name):
        function = {
            "GENERATE_RANJID": "generate_ranjid_sql",
            "CONFIGURE": "configure_sql",
        }.get(name)
        if function is None:
            raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
        # `from ... import` replaces the text of an AttributeError with its own.
        raise ImportError(
            f"{__name__}.{name} is now {function}(earlier_ranjids_checked=True). Before 0.6.0, "
            "PostgreSQL could issue RanjIds with a wrong timestamp, and the corrected generators "
            "can issue those IDs a second time. Read this before you upgrade an existing "
            f"database: {_GUIDE}",
            name=__name__,
        )
