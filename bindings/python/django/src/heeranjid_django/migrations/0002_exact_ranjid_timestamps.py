"""Replace RanjId generators that round large timestamps (PostgreSQL only).

The generators of heeranjid 0.5 and earlier issued some RanjIds with a wrong
timestamp, and the corrected ones can issue the same IDs a second time. If this
database may hold such IDs, the migration stops until you have checked them and
set ``HEERANJID_EARLIER_RANJIDS_CHECKED = True``. The steps are in the guide:
https://github.com/TarunvirBains/HeeRanjID/blob/main/docs/migrations/misdated-ranjids.md
"""

from django.conf import settings
from django.core.exceptions import ImproperlyConfigured
from django.db import migrations

GUIDE = "https://github.com/TarunvirBains/HeeRanjID/blob/main/docs/migrations/misdated-ranjids.md"

ROUNDING_GENERATOR_INSTALLED = """
    SELECT EXISTS (
        SELECT 1 FROM pg_proc
        WHERE oid = to_regprocedure('generate_ranjids(integer, integer, boolean)')
          AND prosrc LIKE '%floor(current_tick /%'
    )
"""


def forwards(apps, schema_editor):
    if schema_editor.connection.vendor != "postgresql":
        return
    from heeranjid.sql import postgres

    with schema_editor.connection.cursor() as cursor:
        cursor.execute(ROUNDING_GENERATOR_INSTALLED)
        if not cursor.fetchone()[0]:
            return

        cursor.execute("SELECT EXISTS (SELECT 1 FROM heer_ranj_node_state WHERE last_id_time > 0)")
        ranjids_issued = cursor.fetchone()[0]
        if ranjids_issued and not getattr(settings, "HEERANJID_EARLIER_RANJIDS_CHECKED", False):
            raise ImproperlyConfigured(
                "This database issued RanjIds with a generator that could give them a wrong "
                "timestamp, and the corrected generator can issue the same IDs a second time. "
                f"Read {GUIDE} and then set HEERANJID_EARLIER_RANJIDS_CHECKED = True."
            )

        cursor.execute(postgres.generate_ranjid_sql(earlier_ranjids_checked=True))
        cursor.execute(postgres.configure_sql(earlier_ranjids_checked=True))
        cursor.execute("SELECT heer_configure()")


class Migration(migrations.Migration):
    dependencies = [("heeranjid_django", "0001_install_heeranjid")]
    operations = [
        # Going back keeps the corrected generators.
        migrations.RunPython(forwards, migrations.RunPython.noop),
    ]
