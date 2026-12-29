"""Replace RanjId generators that round large timestamps (PostgreSQL only).

Stops until you have checked the earlier RanjIds of an existing database. See
``heeranjid_django.earlier_ranjids``.
"""

from django.db import migrations

from heeranjid_django.earlier_ranjids import require_earlier_ranjids_checked


def forwards(apps, schema_editor):
    if schema_editor.connection.vendor != "postgresql":
        return
    from heeranjid.sql import postgres

    with schema_editor.connection.cursor() as cursor:
        require_earlier_ranjids_checked(cursor)
        cursor.execute(postgres.generate_ranjid_sql(earlier_ranjids_checked=True))
        cursor.execute(postgres.configure_sql(earlier_ranjids_checked=True))
        cursor.execute("SELECT heer_configure()")


class Migration(migrations.Migration):
    dependencies = [("heeranjid_django", "0001_install_heeranjid")]
    operations = [
        # Going back keeps the corrected generators.
        migrations.RunPython(forwards, migrations.RunPython.noop),
    ]
