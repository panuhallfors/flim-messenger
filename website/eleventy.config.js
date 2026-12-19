/** @param {import("@11ty/eleventy").UserConfig} eleventyConfig */
module.exports = function (eleventyConfig) {
  eleventyConfig.addPassthroughCopy("src/mobile-icon.png");
  eleventyConfig.addPassthroughCopy("src/css");
  eleventyConfig.addPassthroughCopy("src/_headers");
  // Newest and oldest working versions (decision 003), updated with each release.
  eleventyConfig.addPassthroughCopy("src/versions.json");
  eleventyConfig.addPassthroughCopy("src/robots.txt");
  // The linking page (decision 008): its script, style and the bundled QR code library.
  eleventyConfig.addPassthroughCopy("src/link/link.js");
  eleventyConfig.addPassthroughCopy("src/link/link.css");
  eleventyConfig.addPassthroughCopy("src/link/qr.mjs");

  return {
    dir: {
      input: "src",
      output: "_site",
      includes: "_includes",
    },
    htmlTemplateEngine: "njk",
    markdownTemplateEngine: "njk",
  };
};
