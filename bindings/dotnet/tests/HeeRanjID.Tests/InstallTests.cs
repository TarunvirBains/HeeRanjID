using HeeRanjID;
using HeeRanjID.EFCore;
using Microsoft.EntityFrameworkCore;
using Xunit;

namespace HeeRanjID.Tests;

/// <summary>
/// Installs into real databases. Needs a server in HEERANJID_TEST_POSTGRES or
/// HEERANJID_TEST_MSSQL (connection strings), and does nothing without them.
/// </summary>
public class InstallTests
{
    private sealed class Context(DbContextOptions options) : DbContext(options);

    private static async Task WithNewDatabase(string backend, Func<Context, Task> test)
    {
        var server = Environment.GetEnvironmentVariable($"HEERANJID_TEST_{backend.ToUpperInvariant()}");
        if (string.IsNullOrEmpty(server))
            return;
        var connection = $"{server};Database=heeranjid_{Guid.NewGuid():N}";
        var options = new DbContextOptionsBuilder();
        if (backend == "mssql")
            options.UseSqlServer(connection);
        else
            options.UseNpgsql(connection);

        await using var context = new Context(options.Options);
        await context.Database.EnsureCreatedAsync();
        try
        {
            await test(context);
        }
        finally
        {
            await context.Database.EnsureDeletedAsync();
        }
    }

    private static async Task GenerateBothTypes(Context context)
    {
        Assert.Equal((ushort)1, (await context.GenerateHeerIdAsync(1)).NodeId);
        Assert.Equal((ushort)1, (await context.GenerateRanjIdAsync(1)).NodeId);
    }

    [Theory]
    [InlineData("postgres")]
    [InlineData("mssql")]
    public Task InstallHeeRanjId_WorksInAnEmptyDatabaseAndAgain(string backend) =>
        WithNewDatabase(backend, async context =>
        {
            context.InstallHeeRanjId(EarlierRanjIds.Checked, backend);
            await GenerateBothTypes(context);

            // A second installation keeps the configuration.
            await context.Database.ExecuteSqlRawAsync("UPDATE heer_config SET epoch = '2025-01-01T00:00:00' WHERE id = 1");
            context.InstallHeeRanjId(EarlierRanjIds.Checked, backend);
            await GenerateBothTypes(context);
            Assert.Equal(1, await context.Database.SqlQueryRaw<int>(
                "SELECT CAST(count(*) AS int) AS \"Value\" FROM heer_config WHERE epoch = '2025-01-01T00:00:00'")
                .SingleAsync());
        });

    [Fact]
    public Task InstallHeeRanjId_ReplacesOldGeneratorsForGood() =>
        WithNewDatabase("postgres", async context =>
        {
            // heer_configure() contains the generators. An old one would bring them back.
            var old = SqlHelper.GetInstallSql(EarlierRanjIds.Checked)
                .Replace("div(current_tick, 2::NUMERIC ^ 41)", "floor(current_tick / (2::NUMERIC ^ 41))")
                .Replace("div(current_tick, 2::NUMERIC ^ 29)", "floor(current_tick / (2::NUMERIC ^ 29))");
            await context.Database.ExecuteSqlRawAsync(old);
            Assert.Equal(2, await RoutinesWith(context, "floor(current_tick /"));

            context.InstallHeeRanjId(EarlierRanjIds.Checked);
            Assert.Equal(0, await RoutinesWith(context, "floor(current_tick /"));
            Assert.Equal(2, await RoutinesWith(context, "div(current_tick,"));
            await GenerateBothTypes(context);
        });

    private static Task<int> RoutinesWith(Context context, string text) =>
        context.Database.SqlQueryRaw<int>(
            "SELECT count(*)::int AS \"Value\" FROM pg_proc WHERE proname IN ('heer_configure', 'generate_ranjids')"
            + $" AND strpos(prosrc, '{text}') > 0").SingleAsync();
}
