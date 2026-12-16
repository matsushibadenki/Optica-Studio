import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";

// Optional browser preview. It only exposes the in-memory Rust session, never the desktop file APIs.
function preview() {
  return {
    name: "optica-preview",
    apply: "serve",
    configureServer(server) {
      let process,
        queue = [];
      function start() {
        process = spawn(
          "cargo",
          ["run", "--quiet", "-p", "optica-cli", "--", "preview"],
          { stdio: ["pipe", "pipe", "inherit"] },
        );
        createInterface({ input: process.stdout }).on("line", (line) =>
          queue.shift()?.(line),
        );
        process.on("exit", () => {
          process = null;
          queue.splice(0).forEach((done) => done('{"error":"offline"}'));
        });
      }
      server.httpServer?.on("close", () => process?.kill());
      server.middlewares.use("/__studio", async (req, res) => {
        if (
          req.headers.origin &&
          req.headers.origin !== "http://" + req.headers.host
        ) {
          res.writeHead(403).end();
          return;
        }
        let data = "";
        const url = new URL(req.url, "http://localhost");
        const svg = url.pathname === "/scene";
        if (svg) {
          const preview = url.searchParams.has("kind")
            ? {
                id: +url.searchParams.get("id"),
                revision: +url.searchParams.get("revision"),
                kind: url.searchParams.get("kind"),
                delta_mm: +url.searchParams.get("delta_mm"),
              }
            : null;
          data = JSON.stringify({
            cmd: "svg",
            w: +url.searchParams.get("w"),
            h: +url.searchParams.get("h"),
            preview,
          });
        } else {
          if (
            req.method !== "POST" ||
            req.headers["content-type"] !== "application/json"
          ) {
            res.writeHead(400).end();
            return;
          }
          for await (const chunk of req) {
            data += chunk;
            if (data.length > 1048576) {
              res.writeHead(413).end();
              return;
            }
          }
          try {
            data = JSON.stringify(JSON.parse(data));
          } catch {
            res.writeHead(400).end();
            return;
          }
        }
        if (!process) start();
        queue.push((line) => {
          res.setHeader("Cache-Control", "no-store");
          res.setHeader(
            "Content-Type",
            svg ? "image/svg+xml" : "application/json",
          );
          res.end(svg ? JSON.parse(line).result : line);
        });
        process.stdin.write(data + "\n");
      });
    },
  };
}
export default defineConfig({
  plugins: [react(), preview()],
  server: {
    host: "localhost",
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/target/**", "**/src-tauri/**"] },
  },
});
