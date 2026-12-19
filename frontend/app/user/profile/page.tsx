import type { Metadata } from "next";
import { PredictionHistoryClient } from "@/app/user/my-profile/PredictionHistoryClient";

export const metadata: Metadata = {
  title: "User Profile",
  description:
    "View your PrediFi profile — prediction history, win/loss ratio, total earnings, active positions, claim status across pools, and performance charts.",
  openGraph: {
    title: "User Profile | PrediFi",
    description:
      "View your PrediFi profile — prediction history, win/loss ratio, total earnings, active positions, claim status across pools, and performance charts.",
    url: "https://predifi.app/user/profile",
    siteName: "PrediFi",
    images: [
      {
        url: "https://predifi.app/logo.jpeg",
        width: 1200,
        height: 630,
        alt: "PrediFi User Profile",
      },
    ],
    locale: "en_US",
    type: "website",
  },
  twitter: {
    card: "summary_large_image",
    title: "User Profile | PrediFi",
    description:
      "View your PrediFi profile — prediction history, win/loss ratio, total earnings, active positions, claim status across pools, and performance charts.",
    images: ["https://predifi.app/logo.jpeg"],
  },
};

export default function UserProfilePage() {
  return <PredictionHistoryClient />;
}
