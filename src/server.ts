import { serve } from '@hono/node-server';
import { createApp } from './app.js';
import { createDatabase } from './db.js';

const port = Number(process.env.PORT ?? 8080);
const db = createDatabase();
const app = createApp({ db });

serve({ fetch: app.fetch, port }, (info) => {
  console.log(`Open Mountain Network hub listening on http://0.0.0.0:${info.port}`);
});
