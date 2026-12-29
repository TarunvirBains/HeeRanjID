"""Install HeeRanjID schema and functions/procedures."""

from django.db import migrations

from heeranjid_django.earlier_ranjids import require_earlier_ranjids_checked


def _get_sql_parts(schema_editor):
    """Return the SQL scripts for the current database backend, in order."""
    if schema_editor.connection.vendor == "microsoft":
        from heeranjid.sql import mssql

        return [
            mssql.SCHEMA,
            mssql.SESSION,
            mssql.GENERATE_HEERID,
            mssql.GENERATE_RANJID,
            mssql.CONFIGURE,
            mssql.SEED,
        ]
    from heeranjid.sql import postgres

    return [
        postgres.SCHEMA,
        postgres.SESSION,
        postgres.GENERATE_HEERID,
        # forwards() checks this first.
        postgres.generate_ranjid_sql(earlier_ranjids_checked=True),
        postgres.configure_sql(earlier_ranjids_checked=True),
        postgres.SEED,
    ]


def forwards(apps, schema_editor):
    if schema_editor.connection.vendor == "postgresql":
        # Another installation may have created the generators already.
        with schema_editor.connection.cursor() as cursor:
            require_earlier_ranjids_checked(cursor)

    sql_parts = _get_sql_parts(schema_editor)

    backend = "mssql" if schema_editor.connection.vendor == "microsoft" else "postgres"
    for part in sql_parts:
        if backend == "mssql":
            batches = part.split("\nGO\n")
            for batch in batches:
                batch = batch.strip()
                if batch and batch != "GO":
                    schema_editor.execute(batch)
        else:
            with schema_editor.connection.cursor() as cursor:
                cursor.execute(part)

    # After all SQL parts are executed, call heer_configure() to bake in epoch/precision
    if backend == "mssql":
        schema_editor.execute("EXEC heer_configure")
    else:
        with schema_editor.connection.cursor() as cursor:
            cursor.execute("SELECT heer_configure()")


def backwards(apps, schema_editor):
    vendor = schema_editor.connection.vendor

    if vendor == "microsoft":
        drops = [
            "DROP PROCEDURE IF EXISTS generate_id;",
            "DROP PROCEDURE IF EXISTS generate_ids;",
            "DROP PROCEDURE IF EXISTS generate_ranjid;",
            "DROP PROCEDURE IF EXISTS generate_ranjids;",
            "DROP PROCEDURE IF EXISTS heer_set_node_id;",
            "DROP PROCEDURE IF EXISTS heer_set_ranj_node_id;",
            "DROP FUNCTION IF EXISTS dbo.heer_current_node_id;",
            "DROP FUNCTION IF EXISTS dbo.heer_current_ranj_node_id;",
            "DROP TABLE IF EXISTS heer_ranj_node_state;",
            "DROP TABLE IF EXISTS heer_node_state;",
            "DROP TABLE IF EXISTS heer_config;",
            "DROP TABLE IF EXISTS heer_nodes;",
        ]
    else:
        drops = [
            "DROP FUNCTION IF EXISTS generate_id(INTEGER) CASCADE;",
            "DROP FUNCTION IF EXISTS generate_ids(INTEGER) CASCADE;",
            "DROP FUNCTION IF EXISTS generate_ids(INTEGER, INTEGER) CASCADE;",
            "DROP FUNCTION IF EXISTS generate_ids(INTEGER, INTEGER, BOOLEAN) CASCADE;",
            "DROP FUNCTION IF EXISTS generate_ids(INTEGER, BOOLEAN) CASCADE;",
            "DROP FUNCTION IF EXISTS generate_ranjid() CASCADE;",
            "DROP FUNCTION IF EXISTS generate_ranjid(INTEGER) CASCADE;",
            "DROP FUNCTION IF EXISTS generate_ranjids(INTEGER) CASCADE;",
            "DROP FUNCTION IF EXISTS generate_ranjids(INTEGER, BOOLEAN) CASCADE;",
            "DROP FUNCTION IF EXISTS generate_ranjids(INTEGER, INTEGER, BOOLEAN) CASCADE;",
            "DROP FUNCTION IF EXISTS set_heer_node_id(INTEGER) CASCADE;",
            "DROP FUNCTION IF EXISTS current_heer_node_id() CASCADE;",
            "DROP FUNCTION IF EXISTS set_heer_ranj_node_id(INTEGER) CASCADE;",
            "DROP FUNCTION IF EXISTS current_heer_ranj_node_id() CASCADE;",
            "DROP TABLE IF EXISTS heer_ranj_node_state CASCADE;",
            "DROP TABLE IF EXISTS heer_node_state CASCADE;",
            "DROP TABLE IF EXISTS heer_config CASCADE;",
            "DROP TABLE IF EXISTS heer_nodes CASCADE;",
        ]

    for stmt in drops:
        if vendor == "microsoft":
            schema_editor.execute(stmt)
        else:
            with schema_editor.connection.cursor() as cursor:
                cursor.execute(stmt)


class Migration(migrations.Migration):
    initial = True
    dependencies = []
    operations = [
        migrations.RunPython(forwards, backwards),
    ]
