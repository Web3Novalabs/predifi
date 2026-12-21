import {
  aggregateRevenueData,
  bucketStart,
  buildPdf,
  csvField,
  exportRevenueReport,
  generateRevenueChart,
  type RevenueEntry,
} from "@/lib/revenue";

const ts = (iso: string) => Date.parse(iso) / 1000;

const entries: RevenueEntry[] = [
  {
    timestamp: ts("2026-01-05T10:00:00Z"),
    pool_id: 1,
    pool_name: "BTC",
    source: "referral",
    amount: 10,
  },
  {
    timestamp: ts("2026-01-06T10:00:00Z"),
    pool_id: 1,
    pool_name: "BTC",
    source: "fee_share",
    amount: 5,
  },
  {
    timestamp: ts("2026-01-20T10:00:00Z"),
    pool_id: 2,
    pool_name: "ETH",
    source: "creator_incentive",
    amount: 30,
  },
  {
    timestamp: ts("2026-02-02T10:00:00Z"),
    pool_id: 2,
    pool_name: "ETH",
    source: "referral",
    amount: 2.5,
  },
];

const text = (b: Uint8Array) => String.fromCharCode(...Array.from(b));

describe("bucketStart", () => {
  it("buckets by UTC day, Monday-based week and month", () => {
    const t = ts("2026-01-07T23:59:59Z"); // Wednesday
    expect(bucketStart(t, "day")).toBe("2026-01-07");
    expect(bucketStart(t, "week")).toBe("2026-01-05");
    expect(bucketStart(t, "month")).toBe("2026-01-01");
  });

  it("rolls a Sunday back to the previous Monday across a month boundary", () => {
    expect(bucketStart(ts("2026-03-01T12:00:00Z"), "week")).toBe("2026-02-23");
  });
});

describe("aggregateRevenueData", () => {
  it("totals by source, pool (desc) and period (asc)", () => {
    const d = aggregateRevenueData(entries, { period: "month" });
    expect(d.total).toBe(47.5);
    expect(d.entryCount).toBe(4);
    expect(d.bySource).toEqual({
      creator_incentive: 30,
      referral: 12.5,
      fee_share: 5,
    });
    expect(d.byPool.map((p) => [p.pool_id, p.total])).toEqual([
      [2, 32.5],
      [1, 15],
    ]);
    expect(d.byPeriod.map((p) => [p.period, p.total])).toEqual([
      ["2026-01-01", 45],
      ["2026-02-01", 2.5],
    ]);
  });

  it("filters by inclusive from/to", () => {
    const d = aggregateRevenueData(entries, {
      period: "day",
      from: ts("2026-01-06T10:00:00Z"),
      to: ts("2026-01-20T10:00:00Z"),
    });
    expect(d.entryCount).toBe(2);
    expect(d.total).toBe(35);
  });

  it("drops invalid entries instead of producing NaN", () => {
    const bad = [
      ...entries,
      { ...entries[0], amount: NaN },
      { ...entries[0], timestamp: Infinity },
      { ...entries[0], source: "bogus" as never },
    ];
    const d = aggregateRevenueData(bad, { period: "month" });
    expect(d.total).toBe(47.5);
    expect(d.entryCount).toBe(4);
  });

  it("handles no data", () => {
    const d = aggregateRevenueData([], { period: "week" });
    expect(d).toMatchObject({ total: 0, entryCount: 0, byPool: [], byPeriod: [] });
    expect(generateRevenueChart(d)).toMatchObject({ data: [], max: 0 });
  });
});

describe("generateRevenueChart", () => {
  it("produces one stacked row per period with every source key", () => {
    const chart = generateRevenueChart(aggregateRevenueData(entries, { period: "month" }));
    expect(chart.data[0]).toEqual({
      period: "2026-01-01",
      creator_incentive: 30,
      referral: 10,
      fee_share: 5,
    });
    expect(chart.max).toBe(45);
    expect(chart.series.map((s) => s.key)).toEqual(["creator_incentive", "referral", "fee_share"]);
  });
});

describe("CSV export", () => {
  it("emits header, period rows, pool rows and a total row", () => {
    const f = exportRevenueReport(aggregateRevenueData(entries, { period: "month" }), "csv");
    expect(f.filename).toBe("revenue-month.csv");
    const lines = (f.content as string).trim().split("\r\n");
    expect(lines[0]).toBe("Section,Name,Creator incentive,Referral commission,Fee share,Total");
    expect(lines).toContain("Period (month),2026-01-01,30.00,10.00,5.00,45.00");
    expect(lines).toContain("Pool,ETH (#2),30.00,2.50,0.00,32.50");
    expect(lines[lines.length - 1]).toBe("Total,,30.00,12.50,5.00,47.50");
  });

  it("neutralises spreadsheet formulas and quotes special characters", () => {
    expect(csvField('=HYPERLINK("x")')).toBe('"\'=HYPERLINK(""x"")"');
    expect(csvField("@cmd")).toBe("'@cmd");
    expect(csvField("a,b")).toBe('"a,b"');
    expect(csvField("plain")).toBe("plain");
  });
});

describe("PDF export", () => {
  it("builds a structurally valid PDF with correct xref offsets", () => {
    const f = exportRevenueReport(aggregateRevenueData(entries, { period: "month" }), "pdf");
    expect(f.mimeType).toBe("application/pdf");
    const s = text(f.content as Uint8Array);
    expect(s.startsWith("%PDF-1.4")).toBe(true);
    expect(s.trimEnd().endsWith("%%EOF")).toBe(true);
    const xref = Number(/startxref\n(\d+)/.exec(s)![1]);
    expect(s.slice(xref, xref + 4)).toBe("xref");
    const offsets = [...s.slice(xref).matchAll(/(\d{10}) 00000 n/g)].map((m) => Number(m[1]));
    expect(offsets.length).toBeGreaterThan(3);
    offsets.forEach((o, i) => expect(s.slice(o).startsWith(`${i + 1} 0 obj`)).toBe(true));
    expect(s).toContain("(Revenue report) Tj");
  });

  it("escapes parentheses/backslashes and replaces non-Latin-1 text", () => {
    const s = text(buildPdf(["a (b) \\ c \u00e9"]));
    expect(s).toContain("(a \\(b\\) \\\\ c ?) Tj");
  });

  it("paginates long reports", () => {
    const s = text(buildPdf(Array.from({ length: 120 }, (_, i) => `line ${i}`)));
    expect(s).toContain("/Count 3");
  });
});
