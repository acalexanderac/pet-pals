import type { EarStyle, PetRecipe, TailStyle } from '../types';
import { SemanticCell, Zone } from './canvas';
import { stampHeadAccessory, stampNeckAccessory } from './cat';

/**
 * Plush, tall, non-crushed Dog rigs (Fluffy Dog modeled directly on the user's T3 dawg proportions
 * ~36x24px perched, ~32x28px standing; plus Sleek Dog with smooth rounded head & athletic body).
 */

function stampDogEars(
  c: SemanticCell,
  ears: EarStyle,
  fluffy: boolean,
  hx: number,
  hy: number,
  flare: number,
  profileRight: boolean,
  earBack: boolean,
) {
  if (earBack) {
    // Swept back dynamically during zoomies
    const art =
      ears === 'pointy'
        ? [
            '...EEE..',
            '.EEeee..',
            'Eeeej...',
            '.jj.....',
          ]
        : [
            '....EEEE.',
            '..EEeeeeE',
            '.Eeeeejj.',
            'eeejjj...',
            '.jj......',
          ];
    c.stamp(hx - 2, hy + (ears === 'pointy' ? 0 : 3) - flare, art, Zone.Ear);
    return;
  }

  if (ears === 'pointy') {
    c.stamp(
      hx + 1,
      hy - 4 - flare,
      [
        '..E...........E..',
        '.EEe.........eEE.',
        '.EreE.......EerE.',
        '.Erre.......errE.',
        '.eree.......eere.',
      ],
      Zone.Ear,
    );
    return;
  }

  if (ears === 'round') {
    // Fluffy teddy / poodle round puff ears
    const art = profileRight
      ? [
          '..EEE.........EEE..',
          '.EEeeE.......EeeE..',
          'EeeEee.......eee...',
          'eeejee.......jj....',
          '.ejjj..............',
        ]
      : [
          '..EEE.........EEE..',
          '.EEeeE.......EeeEE.',
          'EeeEee.......eeEeeE',
          'eeejee.......eejeee',
          '.ejjj.........jjje.',
        ];
    c.stamp(hx - 1, hy + 1 - flare, art, Zone.Ear);
    return;
  }

  // Classic lush floppy shaggy mop ears (fluffy_dog — matches user's T3 dawg!) or sleek hound ears!
  if (fluffy) {
    const art = profileRight
      ? [
          '...EEE...........EE...',
          '..EEeeE.........Eee...',
          '.EeeEeeE.......Eeej...',
          'EeeEeeej.......eejj...',
          'eeEeeeej........jj....',
          'ejeeejjj..............',
          '.eejjj................',
          '..ejj.................',
        ]
      : [
          '...EEE...........EEE...',
          '..EEeeE.........EeeEE..',
          '.EeeEeeE.......EeeEeeE.',
          'EeeEeeej.......jeeeEeeE',
          'eeEeeeej.......jeeeeEee',
          'ejeeejjj.......jjjeeejj',
          '.eejjj...........jjjee.',
          '..ejj.............jje..',
        ];
    c.stamp(hx - 3, hy + 3 - flare, art, Zone.Ear);
  } else {
    const art = profileRight
      ? [
          '..EEE...........EE..',
          '.EeeeE.........Eee..',
          'Eeeejj.........ejj..',
          'eeejjj..........j...',
          '.ejjj...............',
          '..jj................',
        ]
      : [
          '..EEE...........EEE..',
          '.EeeeE.........EeeeE.',
          'Eeeejj.........jjeeeE',
          'eeejjj.........jjjeee',
          '.ejjj...........jjje.',
          '..jj.............jj..',
        ];
    c.stamp(hx - 2, hy + 3 - flare, art, Zone.Ear);
  }
}

function stampDogTail(
  c: SemanticCell,
  tail: TailStyle,
  fluffy: boolean,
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
  if (tail === 'plume' || (fluffy && tail === 'curl')) {
    const art = rightSide
      ? [
          '...uUU..',
          '..TTtuU.',
          '.ttTTTuu',
          'tttTTtt.',
          'ttttt...',
          '.ttt....',
        ]
      : [
          '..UUu...',
          '.UutTT..',
          'uuTTTtt.',
          '.ttTTttt',
          '...ttttt',
          '....ttt.',
        ];
    c.stamp(tx, ty + wag, art, Zone.Tail);
    return;
  }
  const art = rightSide
    ? [
        '...uU..',
        '..TtuU.',
        '.ttTT..',
        'tttT...',
        'ttt....',
      ]
    : [
        '..Uu...',
        '.UutT..',
        '..TTtt.',
        '...Tttt',
        '....ttt',
      ];
  c.stamp(tx, ty + wag, art, Zone.Tail);
}

/**
 * Tall, plush 17x12 dog head!
 * 5 rows of shaggy fluffy crown above the eyes, cute low-set crisp eyes, soft rounded muzzle.
 */
function stampDogHeadFront(
  c: SemanticCell,
  recipe: PetRecipe,
  hx: number,
  hy: number,
  opts: { blink?: boolean; sleep?: boolean; happy?: boolean; earFlare?: number; tongue?: boolean },
) {
  const fluffy = recipe.species === 'fluffy_dog';

  // Stamp ears FIRST so they frame the head cleanly without ever covering the eyes!
  stampDogEars(c, recipe.ears, fluffy, hx, hy + 1, opts.earFlare ?? 0, false, false);

  const eyeTop = opts.sleep
    ? '..33fffffbfffff33..'
    : opts.blink
      ? '..33fffffbfffff33..'
      : opts.happy
        ? '..33fzzffbffzzf33..'
        : '..33fwxffbffwxf33..';
  const eyeBot = opts.sleep
    ? '..33fzzffmffzzf33..'
    : opts.blink
      ? '..33fzzffmffzzf33..'
      : opts.happy
        ? '..33ffffmMmffff33..'
        : '..33fcxfmMmfxcf33..';
  const muzzle1 = '..23ffmMMgMMmff32..';
  const muzzle2 = opts.tongue ? '...22mmMMnMMmm22...' : '...22mmMMnMMmm22...';
  const chin = opts.tongue ? '....22iimVmii22....' : '....22iiiiiii22....';

  if (fluffy) {
    // Tall fluffy dome inspired directly by the user's T3 shaggy black dawg!
    c.stamp(
      hx,
      hy,
      [
        '......4.555.4......',
        '....44455555444....',
        '...444444b444444...',
        '..4433344b4433344..',
        '..333ffffbffff333..',
        '..33fffffbfffff33..',
        eyeTop,
        eyeBot,
        muzzle1,
        muzzle2,
        chin,
      ],
      Zone.Crown,
    );
  } else {
    // Smooth rounded dog head with clean forehead dome
    c.stamp(
      hx,
      hy + 1,
      [
        '.....445555544.....',
        '...444444b444444...',
        '..4433333b3333344..',
        '..333ffffbffff333..',
        '..33fffffbfffff33..',
        eyeTop,
        eyeBot,
        muzzle1,
        muzzle2,
        chin,
      ],
      Zone.Crown,
    );
  }

  stampHeadAccessory(c, recipe.accessory, hx + 8, hy - (fluffy ? 1 : 0));
}

function stampDogHeadRight(
  c: SemanticCell,
  recipe: PetRecipe,
  hx: number,
  hy: number,
  opts: { blink?: boolean; happy?: boolean; earFlare?: number; earBack?: boolean; tongue?: boolean },
) {
  const fluffy = recipe.species === 'fluffy_dog';

  // Stamp ears FIRST so the face & eyes always read crisply in front!
  stampDogEars(
    c,
    recipe.ears,
    fluffy,
    hx,
    hy + 1,
    opts.earFlare ?? 0,
    true,
    Boolean(opts.earBack),
  );

  const eyeTop = opts.blink
    ? '..33fffffbfffff33..'
    : opts.happy
      ? '..33ffzzfbfzzff33..'
      : '..33ffwxfffwxff33..';
  const eyeBot = opts.blink
    ? '..33ffzzffmzzff33..'
    : opts.happy
      ? '..33fffffmMMfff33..'
      : '..33ffcxffmMxcf33..';
  const snout1 = '..23fffmMMMgMMm32..';
  const snout2 = opts.tongue ? '...22ffmmMMnVMM2...' : '...22ffmmMMnMMM2...';
  const chin = opts.tongue ? '....222iiivVii2....' : '....222iiiiiii2....';

  if (fluffy) {
    c.stamp(
      hx,
      hy,
      [
        '......4.555.4......',
        '....44455555444....',
        '...444444b444444...',
        '..4433344b4433344..',
        '..333ffffbffff333..',
        '..33fffffbfffff33..',
        eyeTop,
        eyeBot,
        snout1,
        snout2,
        chin,
      ],
      Zone.Crown,
    );
  } else {
    c.stamp(
      hx,
      hy + 1,
      [
        '.....445555544.....',
        '...444444b444444...',
        '..4433333b3333344..',
        '..333ffffbffff333..',
        '..33fffffbfffff33..',
        eyeTop,
        eyeBot,
        snout1,
        snout2,
        chin,
      ],
      Zone.Crown,
    );
  }

  stampHeadAccessory(c, recipe.accessory, hx + 8, hy - (fluffy ? 1 : 0));
}

/** Row 0: Dog `sit` (4 frames) — Plush perched dog modeled directly on your T3 dawg (~36x23px)! */
export function drawDogSit(recipe: PetRecipe, frame: number): SemanticCell {
  const c = new SemanticCell();
  const fluffy = recipe.species === 'fluffy_dog';
  const breath = frame === 1 || frame === 3 ? 1 : 0;
  const wag = frame === 1 ? -1 : frame === 3 ? 1 : 0;

  // Plush tail curling seamlessly behind the right haunch
  stampDogTail(c, recipe.tail, fluffy, 32, 34 + breath, wag, true);

  // Full, rounded 12px-tall shaggy/smooth body behind head!
  c.stamp(
    18,
    30 + breath,
    fluffy
      ? [
          '....4.455544.....',
          '..444433443444...',
          '.44333333333344..',
          '.333333333333334.',
          '.333333i33333333.',
          '.33333i333333332.',
          '23333i3333333322.',
          '22333i3333333222.',
          '22222i222222222..',
          '.2222222222222...',
          '..22222222222....',
        ]
      : [
          '.....4455544.....',
          '...4433333344....',
          '..433333333334...',
          '.33333333333333..',
          '.333333i33333332.',
          '.33333i333333322.',
          '23333i3333333222.',
          '22222i222222222..',
          '.2222222222222...',
          '..22222222222....',
        ],
    Zone.Back,
  );

  // Plush chest + cute rounded draped paws (toe split `q` on the BOTTOM edge, never wheel-hubs!)
  c.stamp(
    9,
    38,
    [
      '....ssSSSSSSss....',
      '...sssSSSSSSsss...',
      '...ssSSSSSSSSss...',
      '..sSSSSssssSSSSs..',
      '.iPPPp......pPPPi.',
      '.ppppp......ppppp.',
      '.ppqpp......ppqpp.',
    ],
    Zone.Chest,
  );

  stampNeckAccessory(c, recipe.accessory, 18, 37 + breath);
  stampDogHeadFront(c, recipe, 10, 29 + breath, {
    blink: frame === 2,
    earFlare: frame === 3 ? 1 : 0,
  });

  c.finishRimAndOutline();
  return c;
}

/** Row 1: Dog `idle` (5 frames) — Full-bodied standing plush pup (~32x26px)! */
export function drawDogIdle(recipe: PetRecipe, frame: number): SemanticCell {
  const c = new SemanticCell();
  const fluffy = recipe.species === 'fluffy_dog';
  const bob = frame === 1 || frame === 3 ? 1 : 0;
  const wag = [-1, 0, 1, 0, -1][frame % 5];

  stampDogTail(c, recipe.tail, fluffy, 7, 29 + bob, wag, false);

  // Plush rounded standing body + real curved hind haunch + stubby rounded paws at y=44!
  c.stamp(
    12,
    31 + bob,
    fluffy
      ? [
          '...4.455554444....',
          '..444333333333SS..',
          '.433333333333sSSS.',
          '.333333i33333sSSSS',
          '.33333i333333sSSSS',
          '.3333i3333333sSSS.',
          '.2222iYYYYYYYsSS..',
          '..222iYYYYYYsSS...',
          '..LLLiLL...LLiLL..',
          '..LLLiLL...LLiLL..',
          '..LLLiLL...LLiLL..',
          '..PPppPp...PPppP..',
          '..ppqppp...ppqpp..',
        ]
      : [
          '....445555444.....',
          '..44333333333SS...',
          '.43333333333sSSS..',
          '.33333i33333sSSSS.',
          '.3333i333333sSSS..',
          '.2222iYYYYYYsSS...',
          '..222iYYYYYsSS....',
          '..LLLiLL...LLiLL..',
          '..LLLiLL...LLiLL..',
          '..LLLiLL...LLiLL..',
          '..LLLiLL...LLiLL..',
          '..PPppPp...PPppP..',
          '..ppqppp...ppqpp..',
        ],
    Zone.Back,
  );

  stampNeckAccessory(c, recipe.accessory, 27, 32 + bob);
  stampDogHeadRight(c, recipe, 20, 21 + bob, {
    blink: frame === 2,
    earFlare: frame === 4 ? 1 : 0,
  });

  c.finishRimAndOutline();
  return c;
}

/** Row 2: Dog `sleep` (4 frames) — Plush curled sleeping pup resting chin on draped paws! */
export function drawDogSleep(recipe: PetRecipe, frame: number): SemanticCell {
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
      '.iPPPp..pPPPi.',
      '.ppppp..ppppp.',
      '.ppqpp..ppqpp.',
    ],
    Zone.Paw,
  );

  stampDogHeadFront(c, recipe, 9, 32 + breath, { sleep: true });
  c.finishRimAndOutline();
  return c;
}

/** Row 3: Dog `play` (6 frames) — Play-bow, joyful bounce with flying ears & pink tongue! */
export function drawDogPlay(recipe: PetRecipe, frame: number): SemanticCell {
  const c = new SemanticCell();
  const fluffy = recipe.species === 'fluffy_dog';
  switch (frame % 6) {
    case 0:
      // Classic play-bow: rump & wagging tail high, front chest low!
      stampDogTail(c, recipe.tail, fluffy, 6, 22, -1, false);
      c.stamp(
        11,
        28,
        [
          '...445544..........',
          '..433333344........',
          '.433333333344......',
          '.3333i333333344....',
          '.333i333333333SS...',
          '..22i33333333sSSS..',
          '..LLi2222222sSSSS..',
          '..LLiLL....sSSSS...',
          '..LLiLL...iPPPpPPp.',
          '..PPppP...pppppppp.',
          '..ppqpp...ppqppqpp.',
        ],
        Zone.Back,
      );
      stampDogHeadRight(c, recipe, 21, 25, { happy: true, earFlare: 1, tongue: true });
      break;
    case 1:
      // Spring crouch
      stampDogTail(c, recipe.tail, fluffy, 7, 30, 1, false);
      c.stamp(
        12,
        33,
        [
          '...445555444......',
          '..433333333344....',
          '.33333i333333SS...',
          '.3333i333333sSSS..',
          '.2222iYYYYYYsSS...',
          '..LLLi.....iLLL...',
          '..LLLi.....iLLL...',
          '..PPpp.....ppPP...',
          '..ppqp.....pqpp...',
        ],
        Zone.Back,
      );
      stampDogHeadRight(c, recipe, 20, 24, { happy: true, tongue: true });
      break;
    case 2:
      // Mid-air joyful hop!
      stampDogTail(c, recipe.tail, fluffy, 6, 21, -1, false);
      c.stamp(
        12,
        25,
        [
          '...445555444......',
          '..433333333344....',
          '.33333i333333SS...',
          '.3333i333333sSSS..',
          '.2222iYYYYYYsSS...',
          'LLLi.......iLLL...',
          'PPpp.......ppPP...',
          'ppqp.......pqpp...',
        ],
        Zone.Back,
      );
      stampDogHeadRight(c, recipe, 20, 15, { happy: true, earFlare: 2, tongue: true });
      break;
    case 3:
      // Peak front-facing joyful hop with flying floppy ears!
      stampDogTail(c, recipe.tail, fluffy, 31, 21, 1, true);
      c.stamp(
        15,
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
      stampDogHeadFront(c, recipe, 15, 14, { happy: true, earFlare: 2, tongue: true });
      break;
    case 4:
      // Soft bouncy landing
      stampDogTail(c, recipe.tail, fluffy, 7, 29, 0, false);
      c.stamp(
        12,
        32,
        [
          '...445555444......',
          '..433333333344....',
          '.33333i333333SS...',
          '.3333i333333sSSS..',
          '.2222iYYYYYYsSS...',
          '..LLLi.....iLLL...',
          '..LLLi.....iLLL...',
          '..PPpp.....ppPP...',
          '..ppqp.....pqpp...',
        ],
        Zone.Back,
      );
      stampDogHeadRight(c, recipe, 20, 23, { happy: true, tongue: true });
      break;
    default:
      // Excited wag + cute raised paw!
      stampDogTail(c, recipe.tail, fluffy, 7, 28, 1, false);
      c.stamp(
        12,
        31,
        [
          '...445555444......',
          '..4333333333SS....',
          '.33333i3333sSSS...',
          '.3333i33333sSSSSPP',
          '.2222iYYYYYsSSSpPp',
          '..LLLiLL...LLi....',
          '..LLLiLL...LL.....',
          '..PPppPp...PPp....',
          '..ppqppp...ppq....',
        ],
        Zone.Back,
      );
      stampDogHeadRight(c, recipe, 20, 21, { happy: true, earFlare: 1, tongue: true });
      break;
  }
  c.finishRimAndOutline();
  return c;
}

/** Row 4: Dog `zoomin` (6 frames) — Full-stride plush gallop with streaming ears & tongue! */
export function drawDogZoomin(recipe: PetRecipe, frame: number): SemanticCell {
  const c = new SemanticCell();
  const fluffy = recipe.species === 'fluffy_dog';
  const phase = frame % 6;
  const lift = [0, 2, 1, 0, 2, 3][phase];
  const by = 32 - lift;

  stampDogTail(c, recipe.tail, fluffy, 5, by - 1, phase % 2 === 0 ? 0 : -1, false);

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
  stampDogHeadRight(c, recipe, 21, by - 9, {
    earBack: true,
    earFlare: lift > 1 ? 1 : 0,
    tongue: true,
  });

  c.finishRimAndOutline();
  return c;
}
