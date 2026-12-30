// Fixes for mission 1. See k04.js for how an edit is written.
module.exports = [
  {
    name: 'probe-scan-text',
    about: 'Scanning a probe now says "key probes" and "probes". Before, it said "key probes" for both numbers. The right word was already in the English and German text files, but nothing used it.',
    edits: [
      { file: 'k01.ssl', find: 'GROUP_GG_NUM + " " + MFD_SCAN_PROBE_TEXT_KEY_PROBES', replace: 'GROUP_GG_NUM + " " + MFD_SCAN_PROBE_TEXT_PROBES' },
    ],
  },
];
