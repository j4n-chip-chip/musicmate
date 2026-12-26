# Putting the server online for free

Two free services, both without a payment card (checked 2026-12-26):

| Part | Service | Free limit |
|---|---|---|
| Server | [Render](https://render.com/docs/free) | 750 hours a month; sleeps after 15 quiet minutes, takes about a minute to wake |
| Database | [Neon](https://neon.com/pricing) | 1 GB, 100 compute hours a month, no end date |

Uploaded pages need lasting storage (like Cloudflare R2) only once scanning goes live.

## Step 1. Make the database (Neon)

1. Open <https://console.neon.tech> and make a new project. Name: `musicmate`. Region: Singapore.
2. Press **Connect** and turn **Connection pooling** off.
3. Copy the line that starts with `postgresql://`. It holds a password: paste it only in step 2, never in chat or code.

## Step 2. Start the server (Render)

1. Open <https://render.com/deploy?repo=https://github.com/j4n-chip-chip/musicmate>. Render reads `render.yaml` and shows one free service.
2. Paste the Neon line in the box **DATABASE_URL**.
3. Press **Apply** (or **Deploy**). The first build is slow, because it builds everything from the start.

## Step 3. Check it

Open the server's address with `/health` at the end, like `https://musicmate-server.onrender.com/health`. You should see `{"status":"ok"}`. The first try after a quiet time takes about a minute.

## Later changes

The server does not update by itself, to save free build minutes. On Render, open the service and press **Manual Deploy**.
