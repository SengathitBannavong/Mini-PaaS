import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// `npm run dev`: the page comes from Vite (hot reload), the API from minipaas.
// Same origin for the browser, so the login cookie works as in production.
const api = 'http://127.0.0.1:3001'

export default defineConfig({
  plugins: [react()],
  server: {
    proxy: Object.fromEntries(
      ['/apps', '/deployments', '/events', '/login', '/logout'].map((p) => [p, api]),
    ),
  },
})
