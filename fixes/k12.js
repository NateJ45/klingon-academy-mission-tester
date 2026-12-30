// Fixes for mission 12. See k04.js for how an edit is written.
module.exports = [
  {
    name: 'debug-build',
    about: "The debug version compiles again. A stray space in one definition cut the ship name VANVO off from its ending, so the compiler stopped on _SAFE. The debug tools always use this fix.",
    edits: [
      { file: 'k12Init.ssi', find: 'VANVO _SAFE ', replace: 'VANVO_SAFE  ' },
    ],
  },
];
