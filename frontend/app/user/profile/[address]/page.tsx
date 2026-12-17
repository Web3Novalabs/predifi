import type { Metadata } from "next";
import { PredictionHistoryClient } from "@/app/user/my-profile/PredictionHistoryClient";

interface PageProps {
  params: Promise<{ address: string }>;
}

export async function generateMetadata({ params }: PageProps): Promise<Metadata> {
  const { address } = await params;
  const decoded = decodeURIComponent(address);
  const short =
    decoded.length > 14 ? `${decoded.slice(0, 6)}…${decoded.slice(-6)}` : decoded;

  return {
    title: `Predictor ${short}`,
    description: `Prediction history, win/loss ratio, total earnings, active positions, and claim status for ${short} on PrediFi.`,
  };
}

export default async function PublicProfilePage({ params }: PageProps) {
  const { address } = await params;
  const decodedAddress = decodeURIComponent(address);

  return <PredictionHistoryClient addressOverride={decodedAddress} />;
}
