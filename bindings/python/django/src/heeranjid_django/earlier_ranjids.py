"""The check that the migrations make before they replace RanjId generators.

The PostgreSQL generators of heeranjid 0.5 and earlier issued some RanjIds with a
wrong timestamp, and the corrected ones can issue the same IDs a second time. The
steps for an existing database are in the guide:
https://github.com/TarunvirBains/HeeRanjID/blob/main/docs/migrations/misdated-ranjids.md
"""

from django.conf import settings
from django.core.exceptions import ImproperlyConfigured

GUIDE = "https://github.com/TarunvirBains/HeeRanjID/blob/main/docs/migrations/misdated-ranjids.md"

# heer_configure() contains the generators and installs them each time it runs.
# Anything that does not split the timestamp with div() counts as an old one.
OLD_GENERATORS_INSTALLED = """
    SELECT EXISTS (
        SELECT 1 FROM pg_proc
        WHERE pronamespace = to_regnamespace(quote_ident(current_schema()))
          AND (proname = 'heer_configure' OR (proname = 'generate_ranjids' AND pronargs = 3))
          AND strpos(prosrc, 'div(current_tick, 2::NUMERIC ^ 41)') = 0
    )
"""


def require_earlier_ranjids_checked(cursor):
    """Stop if the database has old generators and the operator has not confirmed.

    The database may have them without any earlier migration of this app, if the
    SQL was installed in another way. Call this before anything replaces them, on
    PostgreSQL only.

    Raises:
        ImproperlyConfigured: there are old generators, and the setting
            ``HEERANJID_EARLIER_RANJIDS_CHECKED`` is not exactly ``True``.
    """
    cursor.execute(OLD_GENERATORS_INSTALLED)
    if not cursor.fetchone()[0]:
        return
    if getattr(settings, "HEERANJID_EARLIER_RANJIDS_CHECKED", False) is not True:
        raise ImproperlyConfigured(
            "This database has RanjId generators that could give an ID a wrong timestamp, and the "
            "corrected generators can issue the same IDs a second time. "
            f"Read {GUIDE} and then set HEERANJID_EARLIER_RANJIDS_CHECKED = True."
        )
