"use client";

import { useMemo, useState } from "react";
import {
  Area,
  AreaChart,
  Bar,
  CartesianGrid,
  Cell,
  ComposedChart,
  Line,
  Pie,
  PieChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui";
import { formatChartValue } from "@/lib/stakeFilters";
import { cn } from "@/lib/utils";
import {
  getWinLossRatio,
  type PerformancePoint,
  type ProfileStats,
} from "@/lib/api/profile";

const WIN_COLOR = "#34d399";
const LOSS_COLOR = "#f87171";
const PENDING_COLOR = "#71717a";
const EARNINGS_COLOR = "#37B7C3";
const STAKED_COLOR = "#6366f1";
const PROFIT_COLOR = "#f59e0b";

type Timeframe = "7d" | "30d" | "90d" | "all";
type ChartMode = "cumulative" | "daily";

const TIMEFRAMES: { value: Timeframe; label: string; days: number | null }[] = [
  { value: "7d", label: "7D", days: 7 },
  { value: "30d", label: "30D", days: 30 },
  { value: "90d", label: "90D", days: 90 },
  { value: "all", label: "All", days: null },
];

interface ChartDatum {
  day: string;
  staked: number;
  earnings: number;
  netPnl: number;
  predictions: number;
  wins: number;
  losses: number;
  pending: number;
  cumulativeWinRate: number | null;
}

interface TooltipEntry {
  value?: number;
  dataKey?: string;
  name?: string;
  color?: string;
}

function formatDayLabel(isoDay: string): string {
  const d = new Date(isoDay);
  if (Number.isNaN(d.getTime())) return isoDay;
  return d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

function filterByTimeframe(points: PerformancePoint[], timeframe: Timeframe): PerformancePoint[] {
  const days = TIMEFRAMES.find((t) => t.value === timeframe)?.days ?? null;
  if (days === null || points.length === 0) return points;

  const latestMs = Math.max(...points.map((p) => new Date(p.day).getTime()));
  if (!Number.isFinite(latestMs)) return points;

  const cutoff = latestMs - (days - 1) * 24 * 60 * 60 * 1000;
  return points.filter((p) => {
    const ms = new Date(p.day).getTime();
    return Number.isNaN(ms) || ms >= cutoff;
  });
}

function buildChartSeries(points: PerformancePoint[], mode: ChartMode): ChartDatum[] {
  let cumStaked = 0;
  let cumEarnings = 0;
  let cumWins = 0;
  let cumLosses = 0;

  return points.map((p) => {
    const wins = p.wins ?? 0;
    const losses = p.losses ?? 0;
    const pending = Math.max(0, p.predictions - wins - losses);

    cumStaked += p.staked;
    cumEarnings += p.earnings;
    cumWins += wins;
    cumLosses += losses;

    const settled = cumWins + cumLosses;
    const cumulativeWinRate = settled > 0 ? Number(((cumWins / settled) * 100).toFixed(1)) : null;

    const staked = mode === "cumulative" ? cumStaked : p.staked;
    const earnings = mode === "cumulative" ? cumEarnings : p.earnings;

    return {
      day: formatDayLabel(p.day),
      staked,
      earnings,
      netPnl: earnings - staked,
      predictions: p.predictions,
      wins,
      losses,
      pending,
      cumulativeWinRate,
    };
  });
}

function EarningsTooltip({
  active,
  payload,
  label,
}: {
  active?: boolean;
  payload?: TooltipEntry[];
  label?: string;
}) {
  if (!active || !payload || payload.length === 0) return null;

  const labelMap: Record<string, string> = {
    earnings: "Earnings",
    staked: "Staked",
    netPnl: "Net P&L",
  };

  return (
    <div className="bg-zinc-900 border border-white/10 p-3 rounded-lg shadow-xl space-y-1.5 min-w-[160px]">
      <p className="text-zinc-400 text-xs font-medium">{label}</p>
      {payload.map((entry) => {
        const key = String(entry.dataKey ?? entry.name ?? "");
        const val = typeof entry.value === "number" ? entry.value : 0;
        return (
          <div key={key} className="flex items-center justify-between gap-4 text-xs">
            <span className="flex items-center gap-1.5 text-zinc-300">
              <span
                className="h-2 w-2 rounded-full"
                style={{ backgroundColor: entry.color ?? EARNINGS_COLOR }}
              />
              {labelMap[key] ?? key}
            </span>
            <span
              className={cn(
                "font-mono font-semibold",
                key === "netPnl"
                  ? val >= 0
                    ? "text-emerald-400"
                    : "text-red-400"
                  : "text-white",
              )}
            >
              {formatChartValue(val)}
            </span>
          </div>
        );
      })}
    </div>
  );
}

function ActivityTooltip({
  active,
  payload,
  label,
}: {
  active?: boolean;
  payload?: TooltipEntry[];
  label?: string;
}) {
  if (!active || !payload || payload.length === 0) return null;

  return (
    <div className="bg-zinc-900 border border-white/10 p-3 rounded-lg shadow-xl space-y-1.5 min-w-[160px]">
      <p className="text-zinc-400 text-xs font-medium">{label}</p>
      {payload.map((entry) => {
        const key = String(entry.dataKey ?? entry.name ?? "");
        const val = entry.value;
        if (val === undefined || val === null) return null;
        return (
          <div key={key} className="flex items-center justify-between gap-4 text-xs">
            <span className="flex items-center gap-1.5 text-zinc-300 capitalize">
              <span
                className="h-2 w-2 rounded-full"
                style={{ backgroundColor: entry.color ?? EARNINGS_COLOR }}
              />
              {key === "cumulativeWinRate" ? "Win Rate" : key}
            </span>
            <span className="font-mono font-semibold text-white">
              {key === "cumulativeWinRate" ? `${val}%` : val}
            </span>
          </div>
        );
      })}
    </div>
  );
}

export interface PerformanceChartsProps {
  stats: ProfileStats;
  performance: PerformancePoint[];
}

/**
 * Interactive performance visualization suite for the user profile page:
 * - Cumulative or daily Staked vs. Earnings & Net P&L over time
 * - Win / Loss ratio donut chart
 * - Daily prediction activity & cumulative win-rate trend
 */
export function PerformanceCharts({ stats, performance }: PerformanceChartsProps) {
  const [timeframe, setTimeframe] = useState<Timeframe>("all");
  const [mode, setMode] = useState<ChartMode>("cumulative");

  const filteredPerformance = useMemo(
    () => filterByTimeframe(performance, timeframe),
    [performance, timeframe],
  );

  const series = useMemo(
    () => buildChartSeries(filteredPerformance, mode),
    [filteredPerformance, mode],
  );

  const hasOutcomeBreakdown = useMemo(
    () => filteredPerformance.some((p) => (p.wins ?? 0) > 0 || (p.losses ?? 0) > 0),
    [filteredPerformance],
  );

  const winLossData = useMemo(
    () =>
      [
        { name: "Won", value: stats.wins, color: WIN_COLOR },
        { name: "Lost", value: stats.losses, color: LOSS_COLOR },
        { name: "Pending", value: stats.pending, color: PENDING_COLOR },
      ].filter((d) => d.value > 0),
    [stats],
  );

  const { label: ratioLabel } = useMemo(() => getWinLossRatio(stats), [stats]);

  return (
    <section aria-label="Performance tracking charts" className="space-y-4">
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        {/* Earnings & Staked Over Time */}
        <Card className="bg-[#121212] border border-zinc-800/80 text-white lg:col-span-2">
          <CardHeader className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3 pb-2">
            <div>
              <CardTitle className="text-base font-medium">Performance Over Time</CardTitle>
              <p className="text-xs text-zinc-500 mt-0.5">
                Track staked volume, claimed earnings, and net P&amp;L
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <div
                role="group"
                aria-label="Chart aggregation mode"
                className="inline-flex rounded-lg border border-zinc-800 bg-zinc-900/70 p-0.5"
              >
                {(["cumulative", "daily"] as const).map((m) => (
                  <button
                    key={m}
                    type="button"
                    onClick={() => setMode(m)}
                    aria-pressed={mode === m}
                    className={cn(
                      "px-2.5 py-1 text-xs font-medium rounded-md capitalize transition-colors",
                      mode === m
                        ? "bg-zinc-800 text-white"
                        : "text-zinc-400 hover:text-zinc-200",
                    )}
                  >
                    {m}
                  </button>
                ))}
              </div>
              <div
                role="group"
                aria-label="Timeframe filter"
                className="inline-flex rounded-lg border border-zinc-800 bg-zinc-900/70 p-0.5"
              >
                {TIMEFRAMES.map((tf) => (
                  <button
                    key={tf.value}
                    type="button"
                    onClick={() => setTimeframe(tf.value)}
                    aria-pressed={timeframe === tf.value}
                    className={cn(
                      "px-2 py-1 text-xs font-medium rounded-md transition-colors",
                      timeframe === tf.value
                        ? "bg-[#37B7C3]/20 text-[#37B7C3]"
                        : "text-zinc-400 hover:text-zinc-200",
                    )}
                  >
                    {tf.label}
                  </button>
                ))}
              </div>
            </div>
          </CardHeader>

          <CardContent className="space-y-3">
            <div className="flex flex-wrap items-center gap-4 text-xs text-zinc-400">
              <span className="inline-flex items-center gap-1.5">
                <span className="h-2 w-2 rounded-full" style={{ backgroundColor: EARNINGS_COLOR }} />
                Earnings
              </span>
              <span className="inline-flex items-center gap-1.5">
                <span className="h-2 w-2 rounded-full" style={{ backgroundColor: STAKED_COLOR }} />
                Staked
              </span>
              <span className="inline-flex items-center gap-1.5">
                <span className="h-2 w-2 rounded-full" style={{ backgroundColor: PROFIT_COLOR }} />
                Net P&amp;L
              </span>
            </div>

            <div className="h-[250px]">
              {series.length === 0 ? (
                <div className="flex h-full items-center justify-center text-zinc-500 text-sm">
                  No activity in this timeframe yet.
                </div>
              ) : (
                <ResponsiveContainer width="100%" height="100%">
                  <AreaChart data={series} margin={{ top: 8, right: 8, bottom: 0, left: 0 }}>
                    <defs>
                      <linearGradient id="earningsGradient" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="5%" stopColor={EARNINGS_COLOR} stopOpacity={0.35} />
                        <stop offset="95%" stopColor={EARNINGS_COLOR} stopOpacity={0} />
                      </linearGradient>
                      <linearGradient id="stakedGradient" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="5%" stopColor={STAKED_COLOR} stopOpacity={0.25} />
                        <stop offset="95%" stopColor={STAKED_COLOR} stopOpacity={0} />
                      </linearGradient>
                    </defs>
                    <CartesianGrid strokeDasharray="3 3" stroke="rgba(255,255,255,0.05)" vertical={false} />
                    <XAxis
                      dataKey="day"
                      axisLine={false}
                      tickLine={false}
                      tick={{ fill: "#71717a", fontSize: 10 }}
                      dy={8}
                    />
                    <YAxis
                      axisLine={false}
                      tickLine={false}
                      tick={{ fill: "#71717a", fontSize: 10 }}
                      width={52}
                      tickFormatter={(v: number) => formatChartValue(v)}
                    />
                    <Tooltip content={<EarningsTooltip />} />
                    <Area
                      type="monotone"
                      dataKey="staked"
                      stroke={STAKED_COLOR}
                      fill="url(#stakedGradient)"
                      strokeWidth={2}
                    />
                    <Area
                      type="monotone"
                      dataKey="earnings"
                      stroke={EARNINGS_COLOR}
                      fill="url(#earningsGradient)"
                      strokeWidth={2}
                    />
                    <Line
                      type="monotone"
                      dataKey="netPnl"
                      stroke={PROFIT_COLOR}
                      strokeWidth={1.75}
                      dot={false}
                      strokeDasharray="4 4"
                    />
                  </AreaChart>
                </ResponsiveContainer>
              )}
            </div>
          </CardContent>
        </Card>

        {/* Win / Loss Ratio Donut */}
        <Card className="bg-[#121212] border border-zinc-800/80 text-white">
          <CardHeader className="pb-2">
            <CardTitle className="text-base font-medium">Win / Loss Ratio</CardTitle>
            <p className="text-xs text-zinc-500 mt-0.5">
              Outcome distribution across all predictions
            </p>
          </CardHeader>
          <CardContent className="h-[290px] flex flex-col items-center justify-center">
            {winLossData.length === 0 ? (
              <div className="text-zinc-500 text-sm">No settled predictions yet.</div>
            ) : (
              <>
                <div className="relative w-full h-[195px]">
                  <ResponsiveContainer width="100%" height="100%">
                    <PieChart>
                      <Pie
                        data={winLossData}
                        dataKey="value"
                        nameKey="name"
                        innerRadius={56}
                        outerRadius={82}
                        paddingAngle={2}
                      >
                        {winLossData.map((entry) => (
                          <Cell key={entry.name} fill={entry.color} />
                        ))}
                      </Pie>
                      <Tooltip
                        // eslint-disable-next-line @typescript-eslint/no-explicit-any
                        formatter={(value: any, name: any) => [value ?? 0, name ?? ""]}
                        contentStyle={{
                          background: "#18181b",
                          border: "1px solid rgba(255,255,255,0.1)",
                          borderRadius: 8,
                          color: "#fff",
                        }}
                      />
                    </PieChart>
                  </ResponsiveContainer>
                  <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center">
                    <span className="text-[10px] uppercase tracking-wider text-zinc-500">
                      W/L Ratio
                    </span>
                    <span className="text-xl font-bold font-mono text-white">
                      {ratioLabel}
                    </span>
                    <span className="text-[11px] text-[#37B7C3] font-mono">
                      {stats.win_rate.toFixed(0)}% win
                    </span>
                  </div>
                </div>

                <div className="flex flex-wrap items-center justify-center gap-4 mt-3 text-xs">
                  {winLossData.map((entry) => (
                    <div key={entry.name} className="flex items-center gap-1.5">
                      <span
                        className="h-2 w-2 rounded-full"
                        style={{ backgroundColor: entry.color }}
                      />
                      <span className="text-zinc-300">
                        {entry.name} <span className="font-mono text-zinc-400">({entry.value})</span>
                      </span>
                    </div>
                  ))}
                </div>
              </>
            )}
          </CardContent>
        </Card>
      </div>

      {/* Daily Activity & Win Rate Trend */}
      <Card className="bg-[#121212] border border-zinc-800/80 text-white">
        <CardHeader className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-2 pb-2">
          <div>
            <CardTitle className="text-base font-medium">
              Daily Activity &amp; Win Rate Trend
            </CardTitle>
            <p className="text-xs text-zinc-500 mt-0.5">
              {hasOutcomeBreakdown
                ? "Daily wins, losses, pending predictions, and cumulative win rate"
                : "Daily prediction count across pools"}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-4 text-xs text-zinc-400">
            {hasOutcomeBreakdown ? (
              <>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full" style={{ backgroundColor: WIN_COLOR }} />
                  Wins
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full" style={{ backgroundColor: LOSS_COLOR }} />
                  Losses
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full" style={{ backgroundColor: PENDING_COLOR }} />
                  Pending
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full" style={{ backgroundColor: EARNINGS_COLOR }} />
                  Win Rate %
                </span>
              </>
            ) : (
              <span className="inline-flex items-center gap-1.5">
                <span className="h-2 w-2 rounded-full" style={{ backgroundColor: EARNINGS_COLOR }} />
                Predictions
              </span>
            )}
          </div>
        </CardHeader>
        <CardContent className="h-[220px]">
          {series.length === 0 ? (
            <div className="flex h-full items-center justify-center text-zinc-500 text-sm">
              Place predictions to track your accuracy and activity over time.
            </div>
          ) : (
            <ResponsiveContainer width="100%" height="100%">
              <ComposedChart data={series} margin={{ top: 8, right: 8, bottom: 0, left: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="rgba(255,255,255,0.05)" vertical={false} />
                <XAxis
                  dataKey="day"
                  axisLine={false}
                  tickLine={false}
                  tick={{ fill: "#71717a", fontSize: 10 }}
                  dy={8}
                />
                <YAxis
                  yAxisId="count"
                  allowDecimals={false}
                  axisLine={false}
                  tickLine={false}
                  tick={{ fill: "#71717a", fontSize: 10 }}
                  width={36}
                />
                {hasOutcomeBreakdown && (
                  <YAxis
                    yAxisId="rate"
                    orientation="right"
                    domain={[0, 100]}
                    axisLine={false}
                    tickLine={false}
                    tick={{ fill: "#71717a", fontSize: 10 }}
                    width={40}
                    tickFormatter={(v: number) => `${v}%`}
                  />
                )}
                <Tooltip content={<ActivityTooltip />} />
                {hasOutcomeBreakdown ? (
                  <>
                    <Bar yAxisId="count" dataKey="wins" stackId="a" fill={WIN_COLOR} radius={[0, 0, 0, 0]} />
                    <Bar yAxisId="count" dataKey="losses" stackId="a" fill={LOSS_COLOR} radius={[0, 0, 0, 0]} />
                    <Bar yAxisId="count" dataKey="pending" stackId="a" fill={PENDING_COLOR} radius={[4, 4, 0, 0]} />
                    <Line
                      yAxisId="rate"
                      type="monotone"
                      dataKey="cumulativeWinRate"
                      stroke={EARNINGS_COLOR}
                      strokeWidth={2}
                      dot={{ r: 3, fill: EARNINGS_COLOR }}
                      connectNulls
                    />
                  </>
                ) : (
                  <Bar
                    yAxisId="count"
                    dataKey="predictions"
                    fill={EARNINGS_COLOR}
                    radius={[4, 4, 0, 0]}
                  />
                )}
              </ComposedChart>
            </ResponsiveContainer>
          )}
        </CardContent>
      </Card>
    </section>
  );
}
