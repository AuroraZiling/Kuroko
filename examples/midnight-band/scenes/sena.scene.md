---
id: sena
title: Eleven Harbors
chapter: 4
---

## start | The Last Night

@bg studio_clear transition=fade_black(1.2s) wait
@hide all
@bgs hum hum fade=1s volume=0.3
@bgm night fade=2s volume=0.6
@show sena/normal at=far_right enter=slide_right(0.5s)

<!-- @id sena_001 -->
On the last night there is a cake on the desk. It has the shape of a transmitter, or it was dropped.

<!-- @id sena_002 -->
**Sena** (smile, voice=sena_039): The baker. {w=0.3}Thirty-one years without a clarinet, he says, and he wanted to say thank you.

@se switch
@prop onair_lit "The lamp, lit" at=(0.5, 0.14) size=0.12
<!-- @id sena_003 -->
You read the weather. There is wind in it, for the morning. You ask the small boats to be in by two, and they say, one after the other, that they are.

<!-- @id sena_004 -->
**Iwao** (voice=iwao_018): Halcyon, alongside, two on board. {w=0.4}The cat has gone to complain to somebody. All well, Merrow. All well.
@se switch
@prop onair_lit clear

<!-- @id sena_005 -->
Sena takes two harnesses from a hook and holds one out to you.

<!-- @id sena_006 -->
**Sena** (normal, voice=sena_040): You asked. {w=0.3}And anyway, somebody has to change the bulb. It's in the handover list. "One lamp, red, working."

@jump #climb

## climb | A Hundred and Four Bars

@stop bgs:hum fade=1s
@bgs sea sea fade=1s volume=0.5
@bg mast_night "The mast from below, stars, the red lamp far up" transition=dissolve(1s) wait
@hide all

<!-- @id sena_007 -->
A hundred and four bars. She counts them for you, quietly, over her shoulder, so that you have something to do besides look down.

<!-- @id sena_008 -->
**Sena** (voice=sena_041): Fifty. This is where I turned round, the first time.

<!-- @id sena_009 -->
**Sena** (voice=sena_042): Sixty. This is where I turned round, the second time.

<!-- @id sena_010 -->
@choice
- "What made you go on, the third time?" -> @set trust.sena += 1; @jump #third
- "Don't make me laugh. I'm holding on." -> @jump #laugh

## third

<!-- @id sena_011 -->
**Sena** (voice=sena_043): The lamp was out. {w=0.4}You can't turn round when the lamp's out. That's all it ever was, I think. I'm not brave. There's just always a lamp.

@jump #top

## laugh

<!-- @id sena_012 -->
**Sena** (voice=sena_044): Laugh on the bars, then. In between, hold on. It works for most things.

@jump #top

## top | Eleven Harbors

@camera zoom=1.1 pan=(0, 0.04) duration=2s
@cg harbors "The coast from above at night, eleven small clusters of light along a dark shore, Sena beside the lamp" transition=dissolve(1.2s)
@bgm morning fade=3s volume=0.6

<!-- @id sena_013 -->
And then there are no more bars, and there is the whole coast.

<!-- @id sena_014 -->
**Sena** (voice=sena_045): There. Merrow, Little Merrow, Sandgate. That one's Orrin, they have a dog on the pier. {w=0.3}Eight. Nine. {w=0.3}Ten's behind the point, you have to wait for it.

<!-- @id sena_015 -->
You wait for it. A small light comes out from behind the dark, as if it had been called.

<!-- @id sena_016 -->
**Sena** (voice=sena_046): Eleven's too far. But it's there. I know, because once a year a man from there sends me a card. He listens to the weather. He's a dentist. {w=0.4}He's never been on a boat in his life.

<!-- @id sena_017 -->
She unscrews the lamp. For as long as it takes there is no light on the hill at all. {w=0.6}You can hear eleven harbors not saying anything.

@se switch
<!-- @id sena_018 -->
Then it is red again, and it is on her face and on your hands.

<!-- @id sena_019 -->
**Sena** (voice=sena_047): Monday I'd be up on the fortieth floor. {w=0.4}I'd be good at it. That's the awful thing. I'd be really good at it.

@if saw_letter
<!-- @id sena_020 -->
**Sena** (voice=sena_048): You saw the letter, and you never told me what to do. Everybody else told me what to do.
@endif

<!-- @id sena_021 -->
**Sena** (voice=sena_049): So now I'm asking. {w=0.5}What would you do?

<!-- @id sena_022 -->
@choice
- "Go. The lamp will still be a lamp." -> @jump #inland
- "How big does a transmitter have to be?" -> @jump #small

## inland | The Train Inland

<!-- @id sena_023 -->
She does not answer for so long that the lamp goes on and off nine times.

<!-- @id sena_024 -->
**Sena** (voice=sena_050): You know, I think I only wanted to hear it from somebody who'd come up here first.

@bg studio_clear transition=dissolve(1.2s) wait
@camera reset
@hide all
@show sena/smile at=far_right enter=fade(0.5s)
@stop bgs:sea fade=1s
@bgs hum hum volume=0.3

<!-- @id sena_025 -->
At four she does not pull the lever. She takes your hand and puts it there, and puts hers on top.

<!-- @id sena_026 -->
**Sena** (smile, voice=sena_051): One. {w=0.4}Two.

@se switch
@stop all fade=1.5s
<!-- @id sena_027 -->
The house stops humming, one note after the other. {w=0.6}The last one is the bad chair.

@bg shore_dawn transition=dissolve(1.6s) wait
@hide all
@bgm morning fade=3s volume=0.7
@bgs sea sea fade=2s volume=0.4

<!-- @id sena_028 -->
In spring there is a card. It shows forty floors, all glass. On the back it says: "You can't see one. {w=0.4}But I telephoned the dentist, and he says they still can."

<!-- @id sena_029 -->
You are the one who has the key now. It is on no list. {w=0.4}"One lamp, red, working."

@set persistent.broadcasts += 1
@ending inland "The Train Inland"

## small | A Small Station

<!-- @id sena_030 -->
**Sena** (voice=sena_052): What?

<!-- @id sena_031 -->
"To reach eleven harbors. Just that. {w=0.3}How big?"

<!-- @id sena_032 -->
She opens her mouth. She shuts it. You can see her begin to count, and it is not harbors.

<!-- @id sena_033 -->
**Sena** (voice=sena_053): ...About as big as that cake.

@bg studio_clear transition=dissolve(1.2s) wait
@camera reset
@hide all
@show sena/smile at=far_right enter=fade(0.5s)
@stop bgs:sea fade=1s
@bgs hum hum volume=0.3

<!-- @id sena_034 -->
At four she pulls the lever, because it is their lever. {w=0.4}Then she takes a pencil and turns over the handover list, and draws on the back of it until it is light.

@se switch
@stop bgs:hum fade=1.5s

<!-- @id sena_035 -->
**Sena** (smile, voice=sena_054): I'll need a crystal, four valves, and somebody who can say "calm" with a gap after it.

@bg shore_dawn transition=dissolve(1.6s) wait
@hide all
@bgm morning fade=2s volume=0.7
@bgs sea sea fade=2s volume=0.4

<!-- @id sena_036 -->
They took away eleven crates. Nobody missed the green receiver. {w=0.4}Nobody missed the bad chair, either; you made sure they were asked.

<!-- @id sena_037 -->
It is on every night, from the room above the bakery, from midnight until somebody falls asleep. The range is about eleven harbors.

<!-- @id sena_038 -->
"Good evening. {w=0.4}This is a small station."

@set persistent.broadcasts += 1
@ending small_station "A Small Station"
