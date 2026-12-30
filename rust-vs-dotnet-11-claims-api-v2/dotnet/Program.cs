using System.Text.Json;
using System.Text.Json.Serialization;
using Microsoft.AspNetCore.Http.HttpResults;
using Npgsql;
using NpgsqlTypes;

var builder = WebApplication.CreateSlimBuilder(args);
builder.Logging.ClearProviders();
builder.Services.ConfigureHttpJsonOptions(o => o.SerializerOptions.TypeInfoResolverChain.Insert(0, AppJson.Default));

// Max Auto Prepare: the Rust drivers prepare and cache statements by default, so Npgsql does the same here.
// The tuned images add settings in DB_OPTIONS (see the Dockerfiles). The code is the same for every C# variant.
var dataSource = NpgsqlDataSource.Create(
    "Host=db;Username=bench;Database=claims;Maximum Pool Size=32;Max Auto Prepare=10;"
    + Environment.GetEnvironmentVariable("DB_OPTIONS"));

var app = builder.Build();

app.MapGet("/health", () => "ok");

app.MapPost("/claims/validate", Results<Ok<ValidationResult>, BadRequest<ValidationResult>> (ClaimRequest claim) =>
{
    var errors = ClaimValidator.Validate(claim, out var total);
    return errors.Count == 0
        ? TypedResults.Ok(new ValidationResult(true, total, null))
        : TypedResults.BadRequest(new ValidationResult(false, 0, errors));
});

app.MapPost("/claims", async Task<Results<Created<ClaimCreated>, BadRequest<ValidationResult>>> (ClaimRequest claim) =>
{
    var errors = ClaimValidator.Validate(claim, out var total);
    if (errors.Count > 0)
        return TypedResults.BadRequest(new ValidationResult(false, 0, errors));

    await using var cmd = dataSource.CreateCommand(
        "INSERT INTO claims (policy_number, claimant_name, claimant_email, incident_date, claim_type, description, total_cents, items) " +
        "VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id");
    cmd.Parameters.Add(new NpgsqlParameter<string> { TypedValue = claim.PolicyNumber });
    cmd.Parameters.Add(new NpgsqlParameter<string> { TypedValue = claim.ClaimantName });
    cmd.Parameters.Add(new NpgsqlParameter<string> { TypedValue = claim.ClaimantEmail });
    cmd.Parameters.Add(new NpgsqlParameter<DateOnly> { TypedValue = claim.IncidentDate!.Value });
    cmd.Parameters.Add(new NpgsqlParameter<string> { TypedValue = claim.Type });
    cmd.Parameters.Add(new NpgsqlParameter { Value = (object?)claim.Description ?? DBNull.Value, NpgsqlDbType = NpgsqlDbType.Text });
    cmd.Parameters.Add(new NpgsqlParameter<long> { TypedValue = total });
    cmd.Parameters.Add(new NpgsqlParameter
    {
        Value = JsonSerializer.SerializeToUtf8Bytes(claim.Items!, AppJson.Default.ListClaimItem),
        NpgsqlDbType = NpgsqlDbType.Jsonb,
    });

    var id = (long)(await cmd.ExecuteScalarAsync())!;
    return TypedResults.Created($"/claims/{id}", new ClaimCreated(id, total));
});

app.Run();

public sealed record ClaimRequest(
    string? PolicyNumber,
    string? ClaimantName,
    string? ClaimantEmail,
    DateOnly? IncidentDate,
    string? Type,
    string? Description,
    List<ClaimItem>? Items);

public sealed record ClaimItem(string? Category, string? Description, int Quantity, long UnitPriceCents);

public sealed record ClaimCreated(long Id, long TotalCents);

public sealed record ValidationResult(bool Valid, long TotalCents, List<string>? Errors);

[JsonSourceGenerationOptions(JsonSerializerDefaults.Web)]
[JsonSerializable(typeof(ClaimRequest))]
[JsonSerializable(typeof(List<ClaimItem>))]
[JsonSerializable(typeof(ClaimCreated))]
[JsonSerializable(typeof(ValidationResult))]
internal partial class AppJson : JsonSerializerContext;

internal static class ClaimValidator
{
    private static readonly string[] Types = ["water", "fire", "storm", "theft", "glass"];
    private static readonly string[] Categories = ["repair", "replacement", "assessment", "other"];
    private const long MaxTotalCents = 50_000_000;

    public static List<string> Validate(ClaimRequest c, out long totalCents)
    {
        var errors = new List<string>();
        totalCents = 0;

        if (!IsPolicyNumber(c.PolicyNumber))
            errors.Add("policyNumber must be POL- followed by 8 digits");
        if (string.IsNullOrWhiteSpace(c.ClaimantName) || !AtMost(c.ClaimantName, 200))
            errors.Add("claimantName is required, max 200 characters");
        if (!IsEmail(c.ClaimantEmail))
            errors.Add("claimantEmail is invalid");

        var today = DateOnly.FromDateTime(DateTime.UtcNow);
        if (c.IncidentDate is not { } date || date > today || date < today.AddDays(-365))
            errors.Add("incidentDate must be within the last 365 days");
        if (c.Type is null || Array.IndexOf(Types, c.Type) < 0)
            errors.Add("type is not a known claim type");
        if (c.Description is not null && !AtMost(c.Description, 2000))
            errors.Add("description max 2000 characters");

        if (c.Items is null || c.Items.Count is 0 or > 100)
        {
            errors.Add("items must contain 1 to 100 entries");
            return errors;
        }

        for (var i = 0; i < c.Items.Count; i++)
        {
            var item = c.Items[i];
            var quantityOk = item.Quantity is >= 1 and <= 1000;
            var priceOk = item.UnitPriceCents is >= 1 and <= 10_000_000;

            if (item.Category is null || Array.IndexOf(Categories, item.Category) < 0)
                errors.Add($"items[{i}].category is not known");
            if (string.IsNullOrWhiteSpace(item.Description) || !AtMost(item.Description, 200))
                errors.Add($"items[{i}].description is required, max 200 characters");
            if (!quantityOk)
                errors.Add($"items[{i}].quantity must be 1 to 1000");
            if (!priceOk)
                errors.Add($"items[{i}].unitPriceCents must be 1 to 10000000");
            if (quantityOk && priceOk)
                totalCents += item.Quantity * item.UnitPriceCents;
        }

        if (totalCents > MaxTotalCents)
            errors.Add("total exceeds the 500000.00 limit");
        return errors;
    }

    // Counts code points, but only if the length does not already settle it. The Rust side does the same.
    private static bool AtMost(string s, int max)
    {
        if (s.Length <= max)
            return true;
        var count = 0;
        foreach (var _ in s.EnumerateRunes())
            count++;
        return count <= max;
    }

    private static bool IsPolicyNumber(string? s)
    {
        if (s is not { Length: 12 } || !s.StartsWith("POL-", StringComparison.Ordinal))
            return false;
        for (var i = 4; i < 12; i++)
            if (!char.IsAsciiDigit(s[i]))
                return false;
        return true;
    }

    private static bool IsEmail(string? s)
    {
        if (s is null || !AtMost(s, 254))
            return false;
        var at = s.IndexOf('@');
        if (at <= 0 || at != s.LastIndexOf('@'))
            return false;
        var dot = s.IndexOf('.', at + 1);
        return dot > at + 1 && dot < s.Length - 1;
    }
}
