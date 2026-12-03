import type { AccessoryId, EarStyle, PetRecipe, TailStyle } from '../types';
import { SemanticCell, Shade, Zone } from './canvas';

/**
 * Plush, plump Neko Atsume / Stardew-proportioned Cat rig!
 * Head is a full 15x11 rounded feline dome (5 rows above eyes!) + crisp triangular cat ears,
 * plump 12px-tall bodies, rounded paws (bottom toe split, zero wheel-hubs!), and graceful S-tail.
 */

function stampCatEars(
  c: SemanticCell,
  ears: EarStyle,
  hx: number,
  hy: number,
  flare: number,
  back: boolean,
) {
  if (back) {
    c.stamp(
      hx + 1,
      hy - 2 - flare,
      [
        '..EE...',
        '.EeeE..',
        'Eeeej..',
        '.eee...',
      ],
      Zone.Ear,
    );
    return;
  }
  if (ears === 'pointy') {
    c.stamp(
      hx,
      hy - 4 - flare,
      [
        '..E.........E..',
        '.EEe.......eEE.',
        '.EreE.....EerE.',
        '.Erre.....errE.',
        '.eree.....eere.',
      ],
      Zone.Ear,
    );
  } else if (ears === 'round') {
    c.stamp(
      hx,
      hy - 3 - flare,
      [
        '..EE.......EE..',
        '.EeeE.....EeeE.',
        '.EreE.....EerE.',
        '.eee.......eee.',
      ],
      Zone.Ear,
    );
  } else {
    c.stamp(
      hx - 1,
      hy - 1 - flare,
      [
        '..EE.........EE..',
        '.EeeE.......EeeE.',
        'Eeejj.......jjeeE',
        '.ejj.........jje.',
      ],
      Zone.Ear,
    );
  }
}

function stampCatTail(
  c: SemanticCell,
  tail: TailStyle,
  tx: number,
  ty: number,
  wag: number,
  rightSide: boolean,
) {
  if (tail === 'bob') {
    c.stamp(
      tx,
      ty + Math.round(wag / 2),
      [
        '..TU..',
        '.TTtu.',
        'tttTu.',
        '.ttt..',
      ],
      Zone.Tail,
    );
    return;
  }
  if (tail === 'plume') {
    const art = rightSide
      ? [
          '...uUU..',
          '..TTtuU.',
          '.ttTTTuu',
          'tttTTtt.',
          'ttttt...',
        ]
      : [
          '..UUu...',
          '.UutTT..',
          'uuTTTtt.',
          '.ttTTttt',
          '...ttttt',
        ];
    c.stamp(tx, ty + wag, art, Zone.Tail);
    return;
  }
  // Classic graceful feline S-curve tail!
  const art = rightSide
    ? [
        '....uU..',
        '...TtuU.',
        '...tTT..',
        '..ttT...',
        '.ttt....',
        'ttt.....',
      ]
    : [
        '..Uu....',
        '.UutT...',
        '..TTt...',
        '...Ttt..',
        '....ttt.',
        '.....ttt',
      ];
  c.stamp(tx, ty + wag, art, Zone.Tail);
}

/**
 * Plump, expressive 15x10 feline head with big cute forehead, rosy cheeks,
 * real colored 2x2 eyes, tiny pink nose & `:3` mouth!
 */
function stampCatHeadFront(
  c: SemanticCell,
  recipe: PetRecipe,
  hx: number,
  hy: number,
  opts: { blink?: boolean; sleep?: boolean; happy?: boolean; earFlare?: number; tongue?: boolean },
) {
  const eyeTop = opts.sleep
    ? '.33ffffbffff33.'
    : opts.blink
      ? '.33ffffbffff33.'
      : opts.happy
        ? '.33fzzfbfzzf33.'
        : '.33fwxfbfwxf33.';
  const eyeBot = opts.sleep
    ? 'a33fzzfvzzff33a'
    : opts.blink
      ? 'a33fzzfvzzff33a'
      : opts.happy
        ? 'a33ffffvffff33a'
        : 'a33fcxfvfxcf33a';
  const mouth = opts.tongue ? '.23fMMiViMMf32.' : '.23fMMiMiMMf32.';

  c.stamp(
    hx,
    hy,
    [
      '....4555554....',
      '..44444b44444..',
      '.4433ffbfff344.',
      '.33ffffbffff33.',
      eyeTop,
      eyeBot,
      mouth,
      '..22fffffff22..',
      '...22iiiii22...',
    ],
    Zone.Crown,
  );

  stampCatEars(c, recipe.ears, hx, hy, opts.earFlare ?? 0, false);
  stampHeadAccessory(c, recipe.accessory, hx + 7, hy - 1);
}

function stampCatHeadRight(
  c: SemanticCell,
  recipe: PetRecipe,
  hx: number,
  hy: number,
  opts: { blink?: boolean; happy?: boolean; earFlare?: number; earBack?: boolean; tongue?: boolean },
) {
  const eyeTop = opts.blink
    ? '.33ffffbffff33.'
    : opts.happy
      ? '.33ffzzbfzzf33.'
      : '.33ffwxbfwxf33.';
  const eyeBot = opts.blink
    ? '.33ffzzfvzzf33a'
    : opts.happy
      ? '.33fffffvfff33a'
      : '.33ffcxffvxc33a';
  const mouth = opts.tongue ? '.23ffMMiViMM32.' : '.23ffMMiMiMM32.';

  c.stamp(
    hx,
    hy,
    [
      '....4555554....',
      '..44444b44444..',
      '.4433ffbfff344.',
      '.33ffffbffff33.',
      eyeTop,
      eyeBot,
      mouth,
      '..22fffffff22..',
      '...22iiiii22...',
    ],
    Zone.Crown,
  );

  stampCatEars(c, recipe.ears, hx, hy, opts.earFlare ?? 0, Boolean(opts.earBack));
  stampHeadAccessory(c, recipe.accessory, hx + 7, hy - 1);
}

export function stampHeadAccessory(c: SemanticCell, acc: AccessoryId, cx: number, topY: number) {
  if (acc === 'sprout') {
    c.set(cx, topY, Zone.Sprout, Shade.Shadow);
    c.set(cx, topY - 1, Zone.Sprout, Shade.Shadow);
    c.fillRect(cx - 2, topY - 2, 2, 2, Zone.Sprout, Shade.Light);
    c.fillRect(cx + 1, topY - 3, 2, 2, Zone.Sprout, Shade.Highlight);
  } else if (acc === 'bow') {
    c.fillRect(cx - 3, topY - 1, 2, 2, Zone.Collar, Shade.Light);
    c.fillRect(cx - 1, topY - 1, 2, 2, Zone.Collar, Shade.Shadow);
    c.fillRect(cx + 1, topY - 1, 2, 2, Zone.Collar, Shade.Light);
  }
}

export function stampNeckAccessory(c: SemanticCell, acc: AccessoryId, cx: number, ny: number) {
  if (acc === 'collar') {
    c.fillRect(cx - 4, ny, 8, 2, Zone.Collar, Shade.Base);
    c.fillRect(cx - 3, ny, 6, 1, Zone.Collar, Shade.Light);
    c.fillRect(cx - 1, ny + 1, 2, 2, Zone.Bell, Shade.Highlight);
  } else if (acc === 'bandana') {
    c.fillRect(cx - 5, ny, 10, 2, Zone.Collar, Shade.Base);
    c.fillRect(cx - 3, ny + 2, 6, 2, Zone.Collar, Shade.Light);
    c.fillRect(cx - 1, ny + 4, 2, 1, Zone.Collar, Shade.Shadow);
  }
}

/** Row 0: Cat `sit` (4 frames) — Plump perched feline loaf with draped paws over border & S-tail! */
export function drawCatSit(recipe: PetRecipe, frame: number): SemanticCell {
  const c = new SemanticCell();
  const breath = frame === 1 || frame === 3 ? 1 : 0;
  const wag = frame === 1 ? -1 : frame === 3 ? 1 : 0;

  stampCatTail(c, recipe.tail, 31, 33 + breath, wag, true);

  // Plump 11px-tall rounded loaf body with curved thigh crease `i`
  c.stamp(
    18,
    31 + breath,
    [
      '.....4455544.....',
      '...44333333444...',
      '..4333333333334..',
      '.333333333333333.',
      '.333333i33333332.',
      '.33333i333333322.',
      '23333i3333333222.',
      '22222i222222222..',
      '.2222222222222...',
      '..22222222222....',
    ],
    Zone.Back,
  );

  // Plush chest + neat rounded draped paws (bottom toe split!)
  c.stamp(
    11,
    38,
    [
      '...ssSSSSSSss...',
      '..sssSSSSSSsss..',
      '..ssSSSSSSSSss..',
      '..sSSSssssSSSs..',
      '.iPPpp....ppPPi.',
      '.ppppp....ppppp.',
      '.ppqpp....ppqpp.',
    ],
    Zone.Chest,
  );

  stampNeckAccessory(c, recipe.accessory, 18, 37 + breath);
  stampCatHeadFront(c, recipe, 11, 29 + breath, {
    blink: frame === 2,
    earFlare: frame === 3 ? 1 : 0,
  });

  c.finishRimAndOutline();
  return c;
}

/** Row 1: Cat `idle` (5 frames) — Plump upright Neko Atsume sitting kitten (~28px tall)! */
export function drawCatIdle(recipe: PetRecipe, frame: number): SemanticCell {
  const c = new SemanticCell();
  const bob = frame === 1 || frame === 3 ? 1 : 0;
  const wag = [-1, 0, 1, 0, -1][frame % 5];

  stampCatTail(c, recipe.tail, 9, 32 + bob, wag, false);

  // Chubby proud sitting kitten torso + curved hind haunch + neat tucked front paws!
  c.stamp(
    14,
    31 + bob,
    [
      '......445544.....',
      '....44333333SS...',
      '...43333333iSSS..',
      '..43333333iSSSS..',
      '..333333i33sSSSS.',
      '..33333i333sSSSS.',
      '..3333i3333sSSS..',
      '..2222i3333sSSS..',
      '...222i2222sSS...',
      '...LLLi22LLiLL...',
      '...LLLi..LLiLL...',
      '...PPpp..pPiPP...',
      '...ppqp..ppqpp...',
    ],
    Zone.Back,
  );

  stampNeckAccessory(c, recipe.accessory, 26, 31 + bob);
  stampCatHeadRight(c, recipe, 18, 22 + bob, {
    blink: frame === 2,
    earFlare: frame === 4 ? 1 : 0,
  });

  c.finishRimAndOutline();
  return c;
}

/** Row 2: Cat `sleep` (4 frames) — Plush cinnamon-roll sleeping loaf with cozy `u u` eyes! */
export function drawCatSleep(recipe: PetRecipe, frame: number): SemanticCell {
  const c = new SemanticCell();
  const breath = frame === 1 || frame === 2 ? 1 : 0;

  c.stamp(
    15,
    33 + breath,
    [
      '.....445555544.....',
      '...4443333333444...',
      '..433333333333334..',
      '.4333333i333333334.',
      '.333333i333333333tt',
      '233333i333333i33ttt',
      '223333i33333i33tTTu',
      '222222222222i2ttTUu',
      '.2222222222222ttuu.',
      '..2222222222222tt..',
    ],
    Zone.Back,
  );

  c.stamp(
    10,
    40,
    [
      '..ssSSSSSSss..',
      '.sssSSSSSSsss.',
      '.iPPpp..ppPPi.',
      '.ppppp..ppppp.',
      '.ppqpp..ppqpp.',
    ],
    Zone.Paw,
  );

  stampCatHeadFront(c, recipe, 10, 32 + breath, { sleep: true });
  c.finishRimAndOutline();
  return c;
}

/** Row 3: Cat `play` (6 frames) — Playful pounce crouch, joyful `^ ^` hop & cute paw bat! */
export function drawCatPlay(recipe: PetRecipe, frame: number): SemanticCell {
  const c = new SemanticCell();
  switch (frame % 6) {
    case 0:
      // Butt-wiggle kitten pounce crouch!
      stampCatTail(c, recipe.tail, 7, 23, -1, false);
      c.stamp(
        12,
        29,
        [
          '...445544.........',
          '..433333344.......',
          '.433333333344.....',
          '.3333i333333344...',
          '.333i333333333SS..',
          '..22i33333333sSSS.',
          '..LLi2222222sSSSS.',
          '..LLiLL....iPPpPPp',
          '..PPppP....ppppppp',
          '..ppqpp....ppqppqp',
        ],
        Zone.Back,
      );
      stampCatHeadRight(c, recipe, 21, 25, { happy: true, earFlare: 1 });
      break;
    case 1:
      stampCatTail(c, recipe.tail, 8, 30, 1, false);
      c.stamp(
        13,
        33,
        [
          '...445555444.....',
          '..433333333344...',
          '.33333i333333SS..',
          '.3333i333333sSSS.',
          '.2222iYYYYYYsSS..',
          '..LLLi.....iLLL..',
          '..LLLi.....iLLL..',
          '..PPpp.....ppPP..',
          '..ppqp.....pqpp..',
        ],
        Zone.Back,
      );
      stampCatHeadRight(c, recipe, 20, 24, { happy: true });
      break;
    case 2:
      stampCatTail(c, recipe.tail, 7, 21, -1, false);
      c.stamp(
        13,
        25,
        [
          '...445555444.....',
          '..433333333344...',
          '.33333i333333SS..',
          '.3333i333333sSSS.',
          '.2222iYYYYYYsSS..',
          'LLLi.......iLLL..',
          'PPpp.......ppPP..',
          'ppqp.......pqpp..',
        ],
        Zone.Back,
      );
      stampCatHeadRight(c, recipe, 20, 16, { happy: true, earFlare: 1, tongue: true });
      break;
    case 3:
      stampCatTail(c, recipe.tail, 30, 21, 1, true);
      c.stamp(
        16,
        25,
        [
          '....44555544....',
          '..443333333344..',
          '.4333sSSSSs3334.',
          '.3333sSSSSs3333.',
          '.2222sSSSSs2222.',
          '.PPpp.YYYY.ppPP.',
          '.ppqp......pqpp.',
        ],
        Zone.Back,
      );
      stampCatHeadFront(c, recipe, 16, 15, { happy: true, earFlare: 1, tongue: true });
      break;
    case 4:
      stampCatTail(c, recipe.tail, 8, 29, 0, false);
      c.stamp(
        13,
        32,
        [
          '...445555444.....',
          '..433333333344...',
          '.33333i333333SS..',
          '.3333i333333sSSS.',
          '.2222iYYYYYYsSS..',
          '..LLLi.....iLLL..',
          '..LLLi.....iLLL..',
          '..PPpp.....ppPP..',
          '..ppqp.....pqpp..',
        ],
        Zone.Back,
      );
      stampCatHeadRight(c, recipe, 20, 23, { happy: true });
      break;
    default:
      // Cute batting paw wave!
      stampCatTail(c, recipe.tail, 9, 30, 1, false);
      c.stamp(
        14,
        31,
        [
          '......445544.....',
          '....44333333SS...',
          '...43333333iSSS..',
          '..33333333iSSSSPP',
          '..33333i33sSSSpPp',
          '..3333i333sSSS...',
          '..2222i333sSS....',
          '...LLLi22LL......',
          '...LLLi..LL......',
          '...PPpp..PPp.....',
          '...ppqp..ppq.....',
        ],
        Zone.Back,
      );
      stampCatHeadRight(c, recipe, 18, 22, { happy: true, earFlare: 1 });
      break;
  }
  c.finishRimAndOutline();
  return c;
}

/** Row 4: Cat `zoomin` (6 frames) — Sleek bounding feline gallop! */
export function drawCatZoomin(recipe: PetRecipe, frame: number): SemanticCell {
  const c = new SemanticCell();
  const phase = frame % 6;
  const lift = [0, 2, 1, 0, 2, 3][phase];
  const by = 32 - lift;

  stampCatTail(c, recipe.tail, 5, by - 1, phase % 2 === 0 ? 0 : -1, false);

  if (phase === 0 || phase === 1 || phase === 5) {
    c.stamp(
      11,
      by,
      [
        '....44555555444....',
        '..4433333333333SS..',
        '.433333i333333sSSS.',
        '.33333i3333333sSSS.',
        '.2222iYYYYYYYYss...',
        'LLLi...........iLLL',
        'PPpp............pPP',
        'ppq..............qp',
      ],
      Zone.Back,
    );
  } else {
    c.stamp(
      13,
      by,
      [
        '...4455555444...',
        '.443333333333SS.',
        '.33333i33333sSSS',
        '.3333i333333sSS.',
        '.2222iYYYYYYss..',
        '...LLLi...iLLL..',
        '...PPpp...ppPP..',
        '...ppqp...pqpp..',
      ],
      Zone.Back,
    );
  }

  stampNeckAccessory(c, recipe.accessory, 28, by + 2);
  stampCatHeadRight(c, recipe, 22, by - 8, {
    earBack: true,
    earFlare: lift > 1 ? 1 : 0,
    tongue: true,
  });

  c.finishRimAndOutline();
  return c;
}
