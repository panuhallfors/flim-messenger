/** @param {import("@11ty/eleventy").UserConfig} eleventyConfig */
module.exports = function (eleventyConfig) {
  eleventyConfig.addPassthroughCopy("src/mobile-icon.png");
  eleventyConfig.addPassthroughCopy("src/css");
  eleventyConfig.addPassthroughCopy("src/_headers");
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
