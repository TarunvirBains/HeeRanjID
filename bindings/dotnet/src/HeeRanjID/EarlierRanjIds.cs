namespace HeeRanjID;

/// <summary>
/// Your statement about the RanjIds an existing PostgreSQL database issued
/// before 0.6.0. Everything that installs the corrected generators asks for it.
/// </summary>
/// <remarks>
/// <para>
/// Up to 0.5, the PostgreSQL generators rounded a quotient when they split a
/// large timestamp, and issued some RanjIds with a wrong timestamp, most of them
/// dated into the future. The corrected generators get to those timestamps later
/// and then <b>issue the same IDs a second time</b>.
/// </para>
/// <para>
/// A new database has nothing to check. Neither has one that only used
/// microsecond precision without a <c>ranj_epoch_offset</c>, no RanjIds, or SQL
/// Server. For any other existing database, run the correction script first. The
/// guide has the affected settings and the steps:
/// https://github.com/TarunvirBains/HeeRanjID/blob/main/docs/migrations/misdated-ranjids.md
/// </para>
/// </remarks>
public enum EarlierRanjIds
{
    /// <summary>
    /// There are none that could be wrong, or they have been corrected.
    /// </summary>
    Checked,
}
