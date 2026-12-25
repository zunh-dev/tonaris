import { type Browser, devices } from "@playwright/test";
const mbps = (n: number) => (n * 1_000_000) / 8;

/** TS-120's reference devices, as the TON-21 suite throttles them (perf/q01.perf.ts). */
export const profiles = {
  desktop: {
    context: { viewport: { width: 1440, height: 900 } },
    cpuRate: 1,
    network: { latency: 30, downloadThroughput: mbps(50), uploadThroughput: mbps(50) },
  },
  mobile: {
    context: { ...devices["Pixel 7"] },
    cpuRate: 4,
    network: { latency: 165, downloadThroughput: mbps(9) * 0.9, uploadThroughput: mbps(1.5) * 0.9 },
  },
};
export type Profile = (typeof profiles)[keyof typeof profiles];

export async function throttled(browser: Browser, profile: Profile, storageState?: string) {
  const context = await browser.newContext({ ...profile.context, storageState });
  const page = await context.newPage();
  const cdp = await context.newCDPSession(page);
  await cdp.send("Network.emulateNetworkConditions", { offline: false, ...profile.network });
  await cdp.send("Emulation.setCPUThrottlingRate", { rate: profile.cpuRate });
  return page;
}
