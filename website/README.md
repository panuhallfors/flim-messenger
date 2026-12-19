# Flim public site

The site at [flim.me](https://flim.me), described in [decision 028](../specs/028-public-site.md). The linking page (`/link`, decision 008) is there; `/versions.json` comes with decision 003.

## Build

```bash
cd website
npm ci
npm run build    # or: npm run serve
```

The result is in `website/_site`, which is not committed.

The `/link` page is tested in Chromium against the real link helper (`cargo build --manifest-path ../servers/link-helper/Cargo.toml`, then `npm test`; `CHROMIUM` and `LINK_HELPER` say where Chromium and the helper are). `HELPER_URL` builds the page for another helper.

## Deployment

[statichost.eu](https://www.statichost.eu/) builds and serves the site, as set in [`statichost.yml`](../statichost.yml). Done by hand, once:

1. Point DNS for `flim.me` at statichost.eu.
2. Create the site there and connect this repository.
3. Add a push webhook, as their documentation describes.

Update the privacy page in the same change as anything that affects what the app or servers do with data.
