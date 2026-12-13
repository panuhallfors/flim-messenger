# Flim public site

The site at [flim.me](https://flim.me), described in [decision 028](../specs/028-public-site.md). The linking page (`/link`) is added with decision 008, and `/versions.json` with decision 003.

## Build

```bash
cd website
npm ci
npm run build    # or: npm run serve
```

The result is in `website/_site`, which is not committed.

## Deployment

[statichost.eu](https://www.statichost.eu/) builds and serves the site, as set in [`statichost.yml`](../statichost.yml). Done by hand, once:

1. Point DNS for `flim.me` at statichost.eu.
2. Create the site there and connect this repository.
3. Add a push webhook, as their documentation describes.

Update the privacy page in the same change as anything that affects what the app or servers do with data.
