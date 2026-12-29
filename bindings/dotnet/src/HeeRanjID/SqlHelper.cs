using System.Reflection;

namespace HeeRanjID;

/// <summary>
/// Provides access to the SQL migration scripts.
/// Reads from a sql/ directory alongside the assembly.
/// </summary>
public static class SqlHelper
{
    private static string? _sqlBasePath;

    /// <summary>
    /// Sets the base path where SQL files are located.
    /// If not set, defaults to a sql/ directory alongside the assembly.
    /// </summary>
    public static string SqlBasePath
    {
        get => _sqlBasePath ?? Path.Combine(
            Path.GetDirectoryName(typeof(SqlHelper).Assembly.Location)!,
            "sql");
        set => _sqlBasePath = value;
    }

    /// <summary>
    /// Returns the SQL of the schema, all generators and <c>heer_configure</c>. The
    /// scripts for <c>mssql</c> contain <c>GO</c> lines, which separate batches.
    /// </summary>
    /// <param name="earlierRanjIds">
    /// Before you run this on an existing database, read <see cref="EarlierRanjIds"/>.
    /// </param>
    /// <param name="backend"><c>postgres</c> or <c>mssql</c>.</param>
    public static string GetInstallSql(EarlierRanjIds earlierRanjIds, string backend = "postgres")
        => string.Join("\n",
            GetSchemaSql(backend),
            GetSessionSql(backend),
            GetGenerateHeerIdSql(backend),
            GetGenerateRanjIdSql(earlierRanjIds, backend),
            GetConfigureSql(earlierRanjIds, backend));

    public static string GetSchemaSql(string backend = "postgres")
        => ReadFile(backend, "schema.sql");

    public static string GetSeedSql(string backend = "postgres")
        => ReadFile(backend, "seed.sql");

    public static string GetGenerateHeerIdSql(string backend = "postgres")
    {
        var subdir = backend == "mssql" ? "procedures" : "functions";
        return ReadFile(backend, Path.Combine(subdir, "generate_heerid.sql"));
    }

    /// <summary>Returns the SQL of the RanjId generators.</summary>
    /// <param name="earlierRanjIds">
    /// Before you run this on an existing database, read <see cref="EarlierRanjIds"/>.
    /// </param>
    /// <param name="backend"><c>postgres</c> or <c>mssql</c>.</param>
    public static string GetGenerateRanjIdSql(EarlierRanjIds earlierRanjIds, string backend = "postgres")
    {
        var subdir = backend == "mssql" ? "procedures" : "functions";
        return ReadFile(backend, Path.Combine(subdir, "generate_ranjid.sql"));
    }

    /// <summary>
    /// Returns the SQL of <c>heer_configure</c>, which installs the generators for the
    /// epoch and precision in <c>heer_config</c>.
    /// </summary>
    /// <param name="earlierRanjIds">
    /// Before you run this on an existing database, read <see cref="EarlierRanjIds"/>.
    /// </param>
    /// <param name="backend"><c>postgres</c> or <c>mssql</c>.</param>
    public static string GetConfigureSql(EarlierRanjIds earlierRanjIds, string backend = "postgres")
    {
        var subdir = backend == "mssql" ? "procedures" : "functions";
        return ReadFile(backend, Path.Combine(subdir, "configure.sql"));
    }

    public static string GetSessionSql(string backend = "postgres")
    {
        var subdir = backend == "mssql" ? "procedures" : "functions";
        return ReadFile(backend, Path.Combine(subdir, "session.sql"));
    }

    private static string ReadFile(string backend, string relativePath)
    {
        var path = Path.Combine(SqlBasePath, backend, relativePath);
        if (!File.Exists(path))
            throw new FileNotFoundException(
                $"SQL file not found: {path}. The package copies the SQL files to the " +
                $"output directory. Set {nameof(SqlBasePath)} if they are elsewhere.", path);
        return File.ReadAllText(path);
    }
}
