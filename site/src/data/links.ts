const repo = "https://github.com/lkgiovani/lkterm";

export const links = {
  repo,
  download: `${repo}/releases/latest`,
  releases: `${repo}/releases`,
  issues: `${repo}/issues`,
  manual: `${repo}/blob/main/docs/manual.md`,
  setup: `${repo}/blob/main/docs/manual.md#antes-de-usar`,
  drop: `${repo}/blob/main/docs/manual.md#arrastar-um-arquivo`,
  development: `${repo}/blob/main/docs/desenvolvimento.md`,
  license: `${repo}/blob/main/LICENSE`,
  font: "https://www.nerdfonts.com/font-downloads",
};

/** A file of public/, with the base path of the page. */
export const asset = (path: string) => `${import.meta.env.BASE_URL}${path}`;
