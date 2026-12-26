# Putting the server online for free

Three free services, all without a payment card (checked 2026-12-26):

| Part | Service | Free limit |
|---|---|---|
| Server | [Render](https://render.com/docs/free) | 750 hours a month; sleeps after 15 quiet minutes, takes about a minute to wake |
| Database | [Neon](https://neon.com/pricing) | 1 GB, 100 compute hours a month, no end date |
| Login emails | [Brevo](https://www.brevo.com/pricing/) | 300 emails a day |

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

## Step 4. Let people sign in (Brevo)

1. Make a free account at <https://www.brevo.com>. Under **Senders**, add the address the emails come from and confirm it.
2. Under **SMTP & API**, open **API keys** and make a new key. It is a secret: paste it only in the next step.
3. On Render, open the service, then **Environment**. Add `BREVO_API_KEY` (the key) and `MAIL_FROM` (the confirmed address). Add both: with only one of them the server refuses to start.
4. Save, then press **Manual Deploy**.

Without these two, the server works but signing in answers "not available".

## Later changes

The server does not update by itself, to save free build minutes. On Render, open the service and press **Manual Deploy**.
