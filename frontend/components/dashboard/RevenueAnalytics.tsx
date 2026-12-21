"use client";

/**
 * RevenueAnalytics (Issue #2303)
 *
 * Revenue breakdown by source, pool and time period with CSV / PDF export.
 * Presentational: it takes already-fetched `entries`, so it can be fed from
 * whichever API ends up serving creator revenue. All maths lives in
 * `lib/revenue.ts`.
 */

import { useMemo, useState } from "react";
import {
  Bar,
  BarChart,
  CartesianGrid,
  Legend,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { Button, Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui";
import {
  REVENUE_SOURCE_LABELS,
  REVENUE_SOURCES,
  aggregateRevenueData,
  downloadRevenueExport,
  exportRevenueReport,
  generateRevenueChart,
  type RevenueEntry,
  type RevenuePeriod,
  type RevenueSource,
} from "@/lib/revenue";

const PERIODS: RevenuePeriod[] = ["day", "week", "month"];

const SOURCE_COLORS: Record<RevenueSource, string> = {
  creator_incentive: "#6366f1",
  referral: "#22c55e",
  fee_share: "#f59e0b",
};

const xlm = (n: number) =>
  `${n.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })} XLM`;

export interface RevenueAnalyticsProps {
  entries: readonly RevenueEntry[];
  defaultPeriod?: RevenuePeriod;
}

export function RevenueAnalytics({ entries, defaultPeriod = "month" }: RevenueAnalyticsProps) {
  const [period, setPeriod] = useState<RevenuePeriod>(defaultPeriod);

  const data = useMemo(() => aggregateRevenueData(entries, { period }), [entries, period]);
  const chart = useMemo(() => generateRevenueChart(data), [data]);

  return (
    <Card className="bg-[#121212] border-none text-white">
      <CardHeader className="pb-3">
        <CardTitle className="text-base font-semibold text-white">Revenue analytics</CardTitle>
        <CardDescription className="text-xs text-zinc-500">
          {xlm(data.total)} across {data.entryCount} payouts
        </CardDescription>
        <div className="flex flex-wrap items-center gap-2 pt-2">
          <div role="group" aria-label="Group revenue by" className="flex gap-2">
            {PERIODS.map((p) => (
              <Button
                key={p}
                size="small"
                variant={p === period ? "primary" : "secondary"}
                aria-pressed={p === period}
                onClick={() => setPeriod(p)}
              >
                {p[0].toUpperCase() + p.slice(1)}
              </Button>
            ))}
          </div>
          <div className="ml-auto flex gap-2">
            {(["csv", "pdf"] as const).map((f) => (
              <Button
                key={f}
                size="small"
                variant="secondary"
                disabled={data.entryCount === 0}
                onClick={() => downloadRevenueExport(exportRevenueReport(data, f))}
              >
                Export {f.toUpperCase()}
              </Button>
            ))}
          </div>
        </div>
      </CardHeader>
      <CardContent className="space-y-6">
        {data.entryCount === 0 ? (
          <p className="text-sm text-zinc-500">No revenue recorded yet.</p>
        ) : (
          <>
            <div
              role="img"
              aria-label={`Revenue per ${period}, stacked by source`}
              style={{ width: "100%", height: 240 }}
            >
              <ResponsiveContainer>
                <BarChart data={chart.data}>
                  <CartesianGrid stroke="#27272a" vertical={false} />
                  <XAxis dataKey="period" stroke="#71717a" fontSize={11} />
                  <YAxis stroke="#71717a" fontSize={11} />
                  <Tooltip
                    formatter={(v) => xlm(Number(v))}
                    contentStyle={{ background: "#18181b", border: "none" }}
                  />
                  <Legend />
                  {chart.series.map((s) => (
                    <Bar
                      key={s.key}
                      dataKey={s.key}
                      name={s.label}
                      stackId="rev"
                      fill={SOURCE_COLORS[s.key]}
                    />
                  ))}
                </BarChart>
              </ResponsiveContainer>
            </div>

            <table className="w-full text-sm">
              <caption className="sr-only">Revenue by pool</caption>
              <thead>
                <tr className="text-left text-xs text-zinc-500">
                  <th scope="col" className="py-1 font-normal">
                    Pool
                  </th>
                  {REVENUE_SOURCES.map((s) => (
                    <th key={s} scope="col" className="py-1 text-right font-normal">
                      {REVENUE_SOURCE_LABELS[s]}
                    </th>
                  ))}
                  <th scope="col" className="py-1 text-right font-normal">
                    Total
                  </th>
                </tr>
              </thead>
              <tbody>
                {data.byPool.map((p) => (
                  <tr key={p.pool_id} className="border-t border-zinc-800">
                    <th scope="row" className="py-2 text-left font-normal">
                      {p.pool_name}
                    </th>
                    {REVENUE_SOURCES.map((s) => (
                      <td key={s} className="py-2 text-right text-zinc-400">
                        {p.bySource[s].toFixed(2)}
                      </td>
                    ))}
                    <td className="py-2 text-right">{p.total.toFixed(2)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </>
        )}
      </CardContent>
    </Card>
  );
}
