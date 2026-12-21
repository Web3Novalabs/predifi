import type { Config } from "tailwindcss";

const config: Config = {
    darkMode: ["class"],
    content: [
        "./app/**/*.{js,ts,jsx,tsx,mdx}",
        "./components/**/*.{js,ts,jsx,tsx,mdx}",
        "./lib/**/*.{js,ts,jsx,tsx,mdx}",
    ],
    theme: {
        extend: {
            colors: {
                background: "var(--background)",
                foreground: "var(--foreground)",
                card: {
                    DEFAULT: "hsl(var(--card))",
                    foreground: "hsl(var(--card-foreground))",
                },
                popover: {
                    DEFAULT: "hsl(var(--popover))",
                    foreground: "hsl(var(--popover-foreground))",
                },
                primary: {
                    DEFAULT: "hsl(var(--primary))",
                    foreground: "hsl(var(--primary-foreground))",
                },
                secondary: {
                    DEFAULT: "hsl(var(--secondary))",
                    foreground: "hsl(var(--secondary-foreground))",
                },
                muted: {
                    DEFAULT: "hsl(var(--muted))",
                    foreground: "hsl(var(--muted-foreground))",
                },
                accent: {
                    DEFAULT: "hsl(var(--accent))",
                    foreground: "hsl(var(--accent-foreground))",
                },
                destructive: {
                    DEFAULT: "hsl(var(--destructive))",
                    foreground: "hsl(var(--destructive-foreground))",
                },
                success: {
                    DEFAULT: "hsl(var(--success))",
                    foreground: "hsl(var(--success-foreground))",
                },
                warning: {
                    DEFAULT: "hsl(var(--warning))",
                    foreground: "hsl(var(--warning-foreground))",
                },
                info: {
                    DEFAULT: "hsl(var(--info))",
                    foreground: "hsl(var(--info-foreground))",
                },
                border: "hsl(var(--border))",
                input: "hsl(var(--input))",
                ring: "hsl(var(--ring))",
                chart: {
                    "1": "hsl(var(--chart-1))",
                    "2": "hsl(var(--chart-2))",
                    "3": "hsl(var(--chart-3))",
                    "4": "hsl(var(--chart-4))",
                    "5": "hsl(var(--chart-5))",
                },
            },
            borderRadius: {
                lg: "var(--radius)",
                md: "calc(var(--radius) - 2px)",
                sm: "calc(var(--radius) - 4px)",
            },
            keyframes: {
                // Page-level fade-in (used by settings panel transitions)
                fadeIn: {
                    from: { opacity: "0", transform: "translateY(10px)" },
                    to:   { opacity: "1", transform: "translateY(0)" },
                },
                // Toast enter: slide in from the right edge
                "toast-in": {
                    from: { opacity: "0", transform: "translateX(calc(100% + 1rem))" },
                    to:   { opacity: "1", transform: "translateX(0)" },
                },
                // Toast exit: slide back out, then collapse height so the stack closes up
                "toast-out": {
                    "0%":   { opacity: "1", transform: "translateX(0)", maxHeight: "200px", marginBottom: "0.5rem" },
                    "60%":  { opacity: "0", transform: "translateX(calc(100% + 1rem))" },
                    "100%": { opacity: "0", transform: "translateX(calc(100% + 1rem))", maxHeight: "0", marginBottom: "0" },
                },
                // Progress bar drains from full width to zero
                "toast-progress": {
                    from: { transform: "scaleX(1)" },
                    to:   { transform: "scaleX(0)" },
                },
                // Skeleton shimmer: a highlight sweeping left to right
                shimmer: {
                    "100%": { transform: "translateX(100%)" },
                },
                // Digital gift wrap entrance
                "gift-wrap-in": {
                    "0%":   { opacity: "0", transform: "translateY(16px) scale(0.85) rotate(-6deg)" },
                    "60%":  { opacity: "1", transform: "translateY(-4px) scale(1.03) rotate(2deg)" },
                    "100%": { opacity: "1", transform: "translateY(0) scale(1) rotate(0deg)" },
                },
                // Gentle idle motion for a wrapped gift
                "gift-bob": {
                    "0%, 100%": { transform: "translateY(0) rotate(-1deg)" },
                    "50%":      { transform: "translateY(-8px) rotate(1deg)" },
                },
                // Unwrap sequence pieces
                "gift-lid-open": {
                    "0%":   { opacity: "1", transform: "translateY(0) rotate(0deg)" },
                    "100%": { opacity: "0", transform: "translateY(-72px) rotate(-18deg)" },
                },
                "gift-bow-drop": {
                    "0%":   { opacity: "1", transform: "translate(0, 0) rotate(0deg)" },
                    "100%": { opacity: "0", transform: "translate(48px, 58px) rotate(38deg)" },
                },
                "gift-reveal": {
                    "0%":   { opacity: "0", transform: "translateY(30px) scale(0.92)" },
                    "100%": { opacity: "1", transform: "translateY(0) scale(1)" },
                },
                "gift-sparkle": {
                    "0%":   { opacity: "0", transform: "scale(0.4) rotate(0deg)" },
                    "35%":  { opacity: "1", transform: "scale(1.15) rotate(20deg)" },
                    "100%": { opacity: "0", transform: "scale(0.7) rotate(45deg) translateY(-20px)" },
                },
            },
            animation: {
                "fade-in":        "fadeIn 0.5s ease-out forwards",
                "toast-in":       "toast-in  0.35s cubic-bezier(0.16, 1, 0.3, 1) forwards",
                "toast-out":      "toast-out 0.4s  cubic-bezier(0.4,  0, 1,   1) forwards",
                "toast-progress": "toast-progress linear forwards",
                shimmer:          "shimmer 1.6s ease-in-out infinite",
                "gift-wrap-in":   "gift-wrap-in 0.8s cubic-bezier(0.2, 0.8, 0.2, 1) both",
                "gift-bob":       "gift-bob 2.6s ease-in-out infinite",
                "gift-lid-open":  "gift-lid-open 0.55s cubic-bezier(0.3, 0, 0.2, 1) 0.25s both",
                "gift-bow-drop":  "gift-bow-drop 0.65s ease-in 0.45s both",
                "gift-reveal":    "gift-reveal 0.95s cubic-bezier(0.2, 0.8, 0.2, 1) 0.7s both",
                "gift-sparkle":   "gift-sparkle 1.1s ease-out 0.85s both",
            },
        },
    },
    plugins: [],
};
export default config;
