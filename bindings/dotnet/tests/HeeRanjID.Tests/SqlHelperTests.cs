using HeeRanjID;
using Xunit;

namespace HeeRanjID.Tests;

public class SqlHelperTests
{
    [Fact]
    public void GetInstallSql_ReturnsNonEmpty()
    {
        string sql = SqlHelper.GetInstallSql(EarlierRanjIds.Checked);
        Assert.False(string.IsNullOrWhiteSpace(sql));
        Assert.Contains("CREATE", sql, StringComparison.OrdinalIgnoreCase);
    }

    [Theory]
    [InlineData("postgres")]
    [InlineData("mssql")]
    public void GetInstallSql_IncludesHeerConfigure(string backend)
    {
        Assert.Contains(
            SqlHelper.GetConfigureSql(EarlierRanjIds.Checked, backend),
            SqlHelper.GetInstallSql(EarlierRanjIds.Checked, backend));
    }

    [Fact]
    public void GetSchemaSql_ReturnsNonEmpty()
    {
        string sql = SqlHelper.GetSchemaSql();
        Assert.False(string.IsNullOrWhiteSpace(sql));
    }

    [Fact]
    public void GetSeedSql_ReturnsNonEmpty()
    {
        string sql = SqlHelper.GetSeedSql();
        Assert.False(string.IsNullOrWhiteSpace(sql));
    }

    [Fact]
    public void GetGenerateHeerIdSql_ReturnsNonEmpty()
    {
        string sql = SqlHelper.GetGenerateHeerIdSql();
        Assert.False(string.IsNullOrWhiteSpace(sql));
    }

    [Fact]
    public void GetGenerateRanjIdSql_ReturnsNonEmpty()
    {
        string sql = SqlHelper.GetGenerateRanjIdSql(EarlierRanjIds.Checked);
        Assert.False(string.IsNullOrWhiteSpace(sql));
    }
}
