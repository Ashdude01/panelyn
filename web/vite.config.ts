import { readFileSync } from 'node:fs';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// The product name is written in one place: crates/protocol.
const rust = readFileSync(new URL('../crates/protocol/src/lib.rs', import.meta.url), 'utf8');
const name = /PRODUCT_NAME: &str = "([^"]+)"/.exec(rust)?.[1];
if (!name) throw new Error('PRODUCT_NAME not found');

export default defineConfig({
  plugins: [react()],
  define: { __PRODUCT_NAME__: JSON.stringify(name) },
  // `npm run dev:real` talks to a panel started with --insecure-cookie on this machine.
  server: { fs: { allow: ['..'] }, proxy: { '/api': 'http://127.0.0.1:8088' } },
});
