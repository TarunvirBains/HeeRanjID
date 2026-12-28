"""Tests that SQL constants load correctly from heeranjid.sql."""
import pytest


class TestPostgresConstants:
    def test_schema_is_nonempty_string(self):
        from heeranjid.sql.postgres import SCHEMA
        assert isinstance(SCHEMA, str)
        assert len(SCHEMA) > 0
        assert "CREATE TABLE" in SCHEMA

    def test_seed_is_nonempty_string(self):
        from heeranjid.sql.postgres import SEED
        assert isinstance(SEED, str)
        assert len(SEED) > 0

    def test_install_is_nonempty_string(self):
        from heeranjid.sql.postgres import INSTALL
        assert isinstance(INSTALL, str)
        assert len(INSTALL) > 0

    def test_session_is_nonempty_string(self):
        from heeranjid.sql.postgres import SESSION
        assert isinstance(SESSION, str)
        assert len(SESSION) > 0

    def test_generate_heerid_is_nonempty_string(self):
        from heeranjid.sql.postgres import GENERATE_HEERID
        assert isinstance(GENERATE_HEERID, str)
        assert len(GENERATE_HEERID) > 0

    @pytest.mark.parametrize("name", ["generate_ranjid_sql", "configure_sql"])
    def test_ranjid_generators_ask_about_earlier_ranjids(self, name):
        from heeranjid.sql import postgres
        function = getattr(postgres, name)
        assert "generate_ranjids" in function(earlier_ranjids_checked=True)
        with pytest.raises(ValueError, match="misdated-ranjids.md"):
            function(earlier_ranjids_checked=False)

    def test_constants_of_0_5_point_at_the_upgrade_guide(self):
        from heeranjid.sql import postgres
        with pytest.raises(ImportError, match="generate_ranjid_sql.*misdated-ranjids.md"):
            from heeranjid.sql.postgres import GENERATE_RANJID  # noqa: F401
        with pytest.raises(ImportError, match="configure_sql.*misdated-ranjids.md"):
            postgres.CONFIGURE
        assert not hasattr(postgres, "NO_SUCH_NAME")


class TestMssqlConstants:
    def test_schema_is_nonempty_string(self):
        from heeranjid.sql.mssql import SCHEMA
        assert isinstance(SCHEMA, str)
        assert len(SCHEMA) > 0
        assert "CREATE TABLE" in SCHEMA

    def test_seed_is_nonempty_string(self):
        from heeranjid.sql.mssql import SEED
        assert isinstance(SEED, str)
        assert len(SEED) > 0

    def test_install_is_nonempty_string(self):
        from heeranjid.sql.mssql import INSTALL
        assert isinstance(INSTALL, str)
        assert len(INSTALL) > 0

    def test_session_is_nonempty_string(self):
        from heeranjid.sql.mssql import SESSION
        assert isinstance(SESSION, str)
        assert len(SESSION) > 0

    def test_generate_heerid_is_nonempty_string(self):
        from heeranjid.sql.mssql import GENERATE_HEERID
        assert isinstance(GENERATE_HEERID, str)
        assert len(GENERATE_HEERID) > 0

    def test_generate_ranjid_is_nonempty_string(self):
        from heeranjid.sql.mssql import GENERATE_RANJID
        assert isinstance(GENERATE_RANJID, str)
        assert len(GENERATE_RANJID) > 0
