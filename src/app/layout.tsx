import type { Metadata, Viewport } from "next";
import { APP_DESCRIPTION, APP_NAME } from "@/core/config/app";
import { buildAppearanceBootScript } from "@/features/settings/services/appearanceDom";
import "./globals.css";

export const metadata: Metadata = {
  title: { default: APP_NAME, template: `%s · ${APP_NAME}` },
  description: APP_DESCRIPTION,
  applicationName: APP_NAME,
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#f5f4fb" },
    { media: "(prefers-color-scheme: dark)", color: "#14182b" },
  ],
};

/**
 * Root document. Deliberately minimal so isolated windows (the future
 * audience route) can render without the operator shell or theme.
 */
export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html lang="en" data-layout="auto" data-text-scale="default" data-motion="system" suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: buildAppearanceBootScript() }} />
      </head>
      <body>{children}</body>
    </html>
  );
}
