import type { Page } from "@playwright/test";

export type BrandResourceObservation = {
  logoSource: string | undefined;
  logoLoaded: boolean;
  iconStatus: number | undefined;
  iconType: string | null | undefined;
  fallbackStatus: number | undefined;
  fallbackType: string | null | undefined;
};

export class ServedBrandResources {
  async observed(page: Page): Promise<BrandResourceObservation> {
    return page.evaluate(async () => {
      const icon = document.querySelector<HTMLLinkElement>("link[rel=\"icon\"]")?.href;
      const fallback = document.querySelector<HTMLLinkElement>("link[rel=\"alternate icon\"]")
        ?.href;
      const logo = document.querySelector<HTMLImageElement>("img[alt=\"Aestra\"]");
      const [iconResponse, fallbackResponse] = await Promise.all([
        icon === undefined ? null : fetch(icon),
        fallback === undefined ? null : fetch(fallback),
      ]);
      return {
        logoSource: logo?.getAttribute("src") ?? undefined,
        logoLoaded: (logo?.naturalWidth ?? 0) >= 160,
        iconStatus: iconResponse?.status,
        iconType: iconResponse?.headers.get("Content-Type"),
        fallbackStatus: fallbackResponse?.status,
        fallbackType: fallbackResponse?.headers.get("Content-Type"),
      };
    });
  }
}
