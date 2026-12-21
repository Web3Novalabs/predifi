/**
 * Organizer revenue analytics (Issue #2303).
 *
 * Pure, dependency-free helpers that turn a flat list of revenue entries into
 * a breakdown by source, pool and time period, a chart-ready series, and a CSV
 * or PDF export.
 *
 * The issue is written for a ticketing product ("ticket tiers, promo codes,
 * merch"). PrediFi has no tickets, so the breakdown dimensions are the revenue
 * a pool creator actually earns: creator incentives, referral commissions and
 * fee shares, per pool.
 *
 * Amounts are whole-token numbers (e.g. XLM), as elsewhere in the frontend.
 * All bucketing is done in UTC so a report reads the same in every timezone.
 */

export type RevenueSource = "creator_incentive" | "referral" | "fee_share";

export const REVENUE_SOURCES: readonly RevenueSource[] = [
  "creator_incentive",
  "referral",
  "fee_share",
];

export const REVENUE_SOURCE_LABELS: Record<RevenueSource, string> = {
  creator_incentive: "Creator incentive",
  referral: "Referral commission",
  fee_share: "Fee share",
};

export type RevenuePeriod = "day" | "week" | "month";

/** One revenue event. `timestamp` is unix seconds. */
export interface RevenueEntry {
  timestamp: number;
  pool_id: number;
  pool_name: string;
  source: RevenueSource;
  amount: number;
}

export interface RevenueQuery {
  period: RevenuePeriod;
  /** Inclusive lower bound, unix seconds. */
  from?: number;
  /** Inclusive upper bound, unix seconds. */
  to?: number;
}

export interface RevenuePeriodRow {
  /** Bucket start, formatted `YYYY-MM-DD` (UTC). */
  period: string;
  total: number;
  bySource: Record<RevenueSource, number>;
}

export interface RevenuePoolRow {
  pool_id: number;
  pool_name: string;
  total: number;
  bySource: Record<RevenueSource, number>;
}

export interface RevenueData {
  query: RevenueQuery;
  total: number;
  entryCount: number;
  bySource: Record<RevenueSource, number>;
  byPool: RevenuePoolRow[];
  byPeriod: RevenuePeriodRow[];
}

function emptyBySource(): Record<RevenueSource, number> {
  return { creator_incentive: 0, referral: 0, fee_share: 0 };
}

function isValidEntry(e: RevenueEntry): boolean {
  return (
    Number.isFinite(e.timestamp) && Number.isFinite(e.amount) && REVENUE_SOURCES.includes(e.source)
  );
}

/** Start of the UTC bucket containing `unixSeconds`, as `YYYY-MM-DD`. */
export function bucketStart(unixSeconds: number, period: RevenuePeriod): string {
  const d = new Date(unixSeconds * 1000);
  let y = d.getUTCFullYear();
  let m = d.getUTCMonth();
  let day = d.getUTCDate();
  if (period === "month") {
    day = 1;
  } else if (period === "week") {
    // Weeks start on Monday.
    const back = (d.getUTCDay() + 6) % 7;
    const monday = new Date(Date.UTC(y, m, day - back));
    y = monday.getUTCFullYear();
    m = monday.getUTCMonth();
    day = monday.getUTCDate();
  }
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${y}-${pad(m + 1)}-${pad(day)}`;
}

/**
 * Aggregate revenue entries by source, pool and time period.
 *
 * Entries with a non-finite amount/timestamp or an unknown source are dropped
 * rather than poisoning the totals with `NaN`. Periods are returned oldest
 * first; pools are returned highest revenue first.
 */
export function aggregateRevenueData(
  entries: readonly RevenueEntry[],
  query: RevenueQuery,
): RevenueData {
  const bySource = emptyBySource();
  const pools = new Map<number, RevenuePoolRow>();
  const periods = new Map<string, RevenuePeriodRow>();
  let total = 0;
  let entryCount = 0;

  for (const e of entries) {
    if (!isValidEntry(e)) continue;
    if (query.from !== undefined && e.timestamp < query.from) continue;
    if (query.to !== undefined && e.timestamp > query.to) continue;

    entryCount += 1;
    total += e.amount;
    bySource[e.source] += e.amount;

    let pool = pools.get(e.pool_id);
    if (!pool) {
      pool = {
        pool_id: e.pool_id,
        pool_name: e.pool_name,
        total: 0,
        bySource: emptyBySource(),
      };
      pools.set(e.pool_id, pool);
    }
    pool.total += e.amount;
    pool.bySource[e.source] += e.amount;

    const key = bucketStart(e.timestamp, query.period);
    let row = periods.get(key);
    if (!row) {
      row = { period: key, total: 0, bySource: emptyBySource() };
      periods.set(key, row);
    }
    row.total += e.amount;
    row.bySource[e.source] += e.amount;
  }

  return {
    query,
    total,
    entryCount,
    bySource,
    byPool: [...pools.values()].sort((a, b) => b.total - a.total || a.pool_id - b.pool_id),
    // `YYYY-MM-DD` sorts chronologically as a string.
    byPeriod: [...periods.values()].sort((a, b) => a.period.localeCompare(b.period)),
  };
}

/** A stacked-bar series: one object per period, one numeric key per source. */
export interface RevenueChart {
  data: Array<{ period: string } & Record<RevenueSource, number>>;
  series: Array<{ key: RevenueSource; label: string }>;
  /** Largest period total, for axis scaling. `0` when there is no data. */
  max: number;
}

/** Convert aggregated data into a chart-ready (recharts-compatible) shape. */
export function generateRevenueChart(data: RevenueData): RevenueChart {
  return {
    data: data.byPeriod.map((p) => ({ period: p.period, ...p.bySource })),
    series: REVENUE_SOURCES.map((key) => ({
      key,
      label: REVENUE_SOURCE_LABELS[key],
    })),
    max: data.byPeriod.reduce((m, p) => Math.max(m, p.total), 0),
  };
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

export type RevenueExportFormat = "csv" | "pdf";

export interface RevenueExport {
  filename: string;
  mimeType: string;
  /** CSV is text; PDF is raw bytes. */
  content: string | Uint8Array;
}

const fmt = (n: number) => n.toFixed(2);

/**
 * Quote a CSV field. Pool names are user-supplied, so a leading `=`, `+`, `-`,
 * `@` (or tab/CR) is prefixed with `'` to stop spreadsheets evaluating it as a
 * formula.
 */
export function csvField(value: string | number): string {
  let s = String(value);
  if (/^[=+\-@\t\r]/.test(s)) s = `'${s}`;
  return /[",\n\r]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
}

function buildCsv(data: RevenueData): string {
  const rows: Array<Array<string | number>> = [];
  rows.push(["Section", "Name", ...REVENUE_SOURCES.map((s) => REVENUE_SOURCE_LABELS[s]), "Total"]);
  for (const p of data.byPeriod) {
    rows.push([
      `Period (${data.query.period})`,
      p.period,
      ...REVENUE_SOURCES.map((s) => fmt(p.bySource[s])),
      fmt(p.total),
    ]);
  }
  for (const p of data.byPool) {
    rows.push([
      "Pool",
      `${p.pool_name} (#${p.pool_id})`,
      ...REVENUE_SOURCES.map((s) => fmt(p.bySource[s])),
      fmt(p.total),
    ]);
  }
  rows.push(["Total", "", ...REVENUE_SOURCES.map((s) => fmt(data.bySource[s])), fmt(data.total)]);
  return rows.map((r) => r.map(csvField).join(",")).join("\r\n") + "\r\n";
}

/** Escape text for a PDF literal string; non-Latin-1 becomes `?`. */
function pdfText(s: string): string {
  return s
    .replace(/[^\x20-\x7e]/g, "?")
    .replace(/\\/g, "\\\\")
    .replace(/\(/g, "\\(")
    .replace(/\)/g, "\\)");
}

function reportLines(data: RevenueData): string[] {
  const lines: string[] = ["Revenue report", ""];
  lines.push(`Period: ${data.query.period}   Entries: ${data.entryCount}`);
  lines.push(`Total revenue: ${fmt(data.total)} XLM`, "");
  lines.push("By source");
  for (const s of REVENUE_SOURCES) {
    lines.push(`  ${REVENUE_SOURCE_LABELS[s]}: ${fmt(data.bySource[s])}`);
  }
  lines.push("", `By ${data.query.period}`);
  for (const p of data.byPeriod) lines.push(`  ${p.period}: ${fmt(p.total)}`);
  lines.push("", "By pool");
  for (const p of data.byPool) {
    lines.push(`  ${p.pool_name} (#${p.pool_id}): ${fmt(p.total)}`);
  }
  return lines;
}

const LINES_PER_PAGE = 48;

/** Build a minimal, valid multi-page PDF (Helvetica, one text line per row). */
export function buildPdf(lines: readonly string[]): Uint8Array {
  const pages: string[][] = [];
  for (let i = 0; i < lines.length; i += LINES_PER_PAGE) {
    pages.push(lines.slice(i, i + LINES_PER_PAGE) as string[]);
  }
  if (pages.length === 0) pages.push([""]);

  // Object layout: 1 catalog, 2 pages, 3 font, then (page, content) pairs.
  const objects: string[] = [];
  const kids = pages.map((_, i) => `${4 + i * 2} 0 R`).join(" ");
  objects[1] = "<< /Type /Catalog /Pages 2 0 R >>";
  objects[2] = `<< /Type /Pages /Kids [${kids}] /Count ${pages.length} >>`;
  objects[3] = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";
  pages.forEach((page, i) => {
    const pageObj = 4 + i * 2;
    const stream =
      "BT /F1 11 Tf 14 TL 50 790 Td\n" +
      page.map((l) => `(${pdfText(l)}) Tj T*`).join("\n") +
      "\nET";
    objects[pageObj] =
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] ` +
      `/Resources << /Font << /F1 3 0 R >> >> /Contents ${pageObj + 1} 0 R >>`;
    objects[pageObj + 1] = `<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`;
  });

  let out = "%PDF-1.4\n";
  const offsets: number[] = [];
  for (let n = 1; n < objects.length; n++) {
    offsets[n] = out.length;
    out += `${n} 0 obj\n${objects[n]}\nendobj\n`;
  }
  const xref = out.length;
  out += `xref\n0 ${objects.length}\n0000000000 65535 f \n`;
  for (let n = 1; n < objects.length; n++) {
    out += `${String(offsets[n]).padStart(10, "0")} 00000 n \n`;
  }
  out += `trailer\n<< /Size ${objects.length} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;

  // Everything is ASCII (pdfText strips the rest), so char codes are bytes.
  const bytes = new Uint8Array(out.length);
  for (let i = 0; i < out.length; i++) bytes[i] = out.charCodeAt(i) & 0xff;
  return bytes;
}

/** Produce a CSV or PDF report for the aggregated data. */
export function exportRevenueReport(data: RevenueData, format: RevenueExportFormat): RevenueExport {
  if (format === "csv") {
    return {
      filename: `revenue-${data.query.period}.csv`,
      mimeType: "text/csv;charset=utf-8",
      content: buildCsv(data),
    };
  }
  return {
    filename: `revenue-${data.query.period}.pdf`,
    mimeType: "application/pdf",
    content: buildPdf(reportLines(data)),
  };
}

/** Trigger a browser download of an export. Browser-only. */
export function downloadRevenueExport(file: RevenueExport): void {
  const part: BlobPart =
    typeof file.content === "string"
      ? file.content
      : (file.content.buffer.slice(
          file.content.byteOffset,
          file.content.byteOffset + file.content.byteLength,
        ) as ArrayBuffer);
  const url = URL.createObjectURL(new Blob([part], { type: file.mimeType }));
  const a = document.createElement("a");
  a.href = url;
  a.download = file.filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}
