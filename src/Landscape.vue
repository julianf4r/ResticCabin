<script setup lang="ts">
// Fixed spacing and silhouettes keep the shoreline stable across renders.
function forest(from: number, to: number, baseline: number, rise: number, height: number, step: number) {
  return Array.from({ length: Math.floor((to - from) / step) }, (_, i) => {
    const x = from + i * step + (Math.sin(i * 57) * step) / 2
    const y = baseline - (rise * (x - from)) / (to - from) + Math.sin(i * 0.7) * 1.5
    const size = height * (0.68 + Math.sin(i * 456) * 0.3 + Math.sin(i * 215) * 0.18)
    return `translate(${x} ${y}) scale(${size * (0.85 + Math.cos(i) * 0.25)} ${size})`
  })
}
const far = forest(344, 610, 162, 27, 0.42, 4)
const peninsula = forest(422, 615, 189, 31, 0.75, 7)
const near = forest(505, 629, 251, 30, 1.8, 14)
</script>

<template>
  <svg class="landscape" viewBox="0 0 600 240" preserveAspectRatio="none" aria-hidden="true">
    <defs>
      <linearGradient id="sky" x2=".15" y2="1">
        <stop stop-color="var(--sky)" />
        <stop offset=".66" stop-color="var(--horizon)" />
      </linearGradient>
      <linearGradient id="water" x2=".15" y2="1">
        <stop stop-color="var(--foam)" />
        <stop offset="1" stop-color="var(--lake)" />
      </linearGradient>
      <linearGradient id="hill" x2=".1" y2="1">
        <stop stop-color="var(--ridge)" />
        <stop offset="1" stop-color="var(--mist)" />
      </linearGradient>
      <radialGradient id="sunlight">
        <stop stop-color="var(--glow)" stop-opacity=".96" />
        <stop offset="1" stop-color="var(--glow)" stop-opacity="0" />
      </radialGradient>
      <path
        id="fir"
        d="M0-55 -3-44 -1-45 -6-38 -3-39 -8-30 -4-32 -10-23 -6-24 -12-15 -7-17 -14-7 -8-10 -15-2 -1-4 -1 1 1 1 1-4 15-2 9-9 13-8 7-17 12-15 6-24 10-23 4-32 8-30 3-39 6-38 1-45 3-44Z"
      />
      <filter id="paper">
        <feTurbulence type="fractalNoise" baseFrequency=".64" numOctaves="3" stitchTiles="stitch" />
      </filter>
    </defs>
    <path fill="url(#sky)" d="M0 0H600V240H0Z" />
    <circle cx="356" cy="81" r="125" fill="url(#sunlight)" />
    <circle cx="356" cy="81" r="36" fill="var(--sun)" />
    <g class="stars" fill="#ffffd8">
      <circle
        v-for="n in 42"
        :key="n"
        :cx="190 + ((n * 73) % 410)"
        :cy="6 + ((n * 39) % 80)"
        :r="(n % 3) * 0.32 + 0.35"
      />
    </g>
    <g fill="var(--cloud)" opacity=".66">
      <path d="M370 59q24-2 36-8 12-5 25-2 13-15 32-8 13-6 34-4l32 4-44 6-59 4z" />
      <path d="M206 83q37-3 52-9 17-12 39-4 10-2 20 2l34 2-54 5zM466 70l56-9 39 3-32 3z" />
    </g>
    <path
      fill="var(--distant)"
      d="m0 142 184-47 41 13 42-9 14 5 28-12 15 4 14 8 21-3 21-11 15-3 15 5 18-12 13 3 20-19 9 2 17-16 16 14 8 2 11 13 21 9 38-19 19 12v92H0Z"
    />
    <path
      fill="var(--cloud)"
      opacity=".85"
      d="m414 90 14-10 13 3 20-19 9 2 17-16 16 14 8 2 11 13 13 6-21-5-13-10 4 9-12-11-5-12-13 28 1-14-17 15 6-14-9 3-12 14-12-3Z"
    />
    <path
      fill="url(#hill)"
      d="M0 117 164 90l34 8 31-9 40 22 15 2 11 7 30 5 33-14 11 2 23-11 16 3 33-13 6-2 33 3 38-13 18-5 20-12 44-4v116H0Z"
    />
    <path fill="var(--mist)" opacity=".7" d="m172 123 100 5 140-9-53 11 101-9-132 30z" />
    <path
      fill="var(--ridge)"
      opacity=".6"
      d="M0 137 162 99l55 11 64 23 51 9 37-7 33-13 28 3 60-19 46-13 64-30v106H0Z"
    />
    <path
      fill="var(--woods)"
      opacity=".68"
      d="M0 129h216l71 18 49 10 63-8 45-13 25-4 41-15 39-9 51-31v94H0Z"
    />
    <path fill="url(#water)" d="M0 159H600V240H0Z" />
    <path fill="var(--foam)" d="M147 160h318l-36 3-136 1 113 3-190 4z" />
    <g fill="var(--woods)">
      <path d="M324 163 600 129v36l-65 4z" />
      <use v-for="t in far" :key="t" href="#fir" :transform="t" />
    </g>
    <path fill="var(--woods)" opacity=".26" d="M314 165 600 166v74l-75-23-44-23-56-15-34-4 40-2z" />
    <g fill="var(--pine)">
      <use v-for="t in peninsula" :key="t" href="#fir" :transform="t" />
      <path d="M387 191 420 184 494 170 556 150 600 142v48l-89 6z" />
    </g>
    <path
      fill="var(--pine)"
      opacity=".37"
      d="M398 193 600 191v49h-90l-24-16-36-7 28-1-17-8-36-6 32-1Z"
    />
    <g fill="none" stroke="var(--shine)" stroke-linecap="round">
      <path
        d="M299 168h67m-94 7h65m6 0h17m-64 7h23m27 3h48m-32 6h17m-97 9h27m-83 10h108m14-4h49m-25 9h62m-28-16h36m-82 26h104m-225 3h84m184-17h21"
      />
      <path d="M340 171h39m-52 9h36m-5 9h10m-42 8h48m-29 6h18m-36 15h57" stroke-width="2" opacity=".7" />
    </g>
    <g stroke="var(--pine)" fill="none" stroke-width="1.6" stroke-linecap="round">
      <path d="M267 54q6 0 9 5 2-6 9-7m-34-13q4-1 8 3 3-5 7-5m32 9q3-1 6 2 1-4 5-5" />
    </g>
    <g transform="translate(450 140)">
      <path d="M0 45V24L18 5l35 3v34Z" fill="#935338" />
      <path d="M0 45V24L18 5l15 19v20Z" fill="#bf7045" />
      <path d="M38 9V0h6v14M-6 26 16 3l34 1 15 19-34 2L16 8 0 26Z" fill="var(--ink)" />
      <path d="m-6 26 22-23 34 1" fill="none" stroke="#f9c994" stroke-width="2" />
      <path d="M6 31h7v8H6zm32-3h6v8h-6zm10 0h6v8h-6z" fill="#ffe09a" />
      <path d="M18 29h9v15h-9z" fill="#532f25" />
      <path
        d="M41-3c9-8-8-10-2-17s-7-13-16-13"
        stroke="var(--cloud)"
        stroke-width="3"
        fill="none"
        opacity=".5"
      />
    </g>
    <path d="M382 192 424 183 472 181 532 173 600 149v39l-90 7Z" fill="var(--ink)" />
    <g fill="var(--ink)">
      <use v-for="t in near" :key="t" href="#fir" :transform="t" />
      <use href="#fir" transform="translate(559 195) scale(1.8 2.55)" />
      <use href="#fir" transform="translate(597 214) scale(2.5 3.6)" />
      <path d="M410 240 520 222 600 187v53Z" />
    </g>
    <path d="M0 0H600V240H0Z" filter="url(#paper)" opacity=".13" style="mix-blend-mode: soft-light" />
  </svg>
</template>
