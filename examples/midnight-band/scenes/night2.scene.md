---
id: night2
title: The Second Night
chapter: 2
---

## start | Rain

@bg studio_rain "The control room, rain running down the window" transition=fade_black(1.2s) wait
@bgs hum hum fade=1s volume=0.3
@bgs rain rain fade=2s volume=0.6
@bgm night fade=2s volume=0.6

<!-- @id night2_001 -->
On the second night it rains. The mast sings in it, one long low note, and the dials have small halos.

@show sena/worried at=far_right enter=slide_right(0.5s)

<!-- @id night2_002 -->
**Sena** (worried, voice=sena_018): Do you hear that?

<!-- @id night2_003 -->
@choice
- "The rain?" -> @jump #hears
- "The mast." -> @set trust.sena += 1; @jump #hears_mast

## hears_mast

<!-- @id night2_004 -->
**Sena** (smile, voice=sena_019): You've got ears. {w=0.3}It took the last one a year.

@jump #letter

## hears

<!-- @id night2_005 -->
**Sena** (normal, voice=sena_020): The mast. When it sings flat, a cable's loose. When it sings sharp, a cable's {shake}very{/shake} loose.

@jump #letter

## letter | An Envelope

<!-- @id night2_006 -->
She puts a mug down beside you. Under the mug there is an envelope, already opened, with a ring of tea on it.

<!-- @id night2_007 -->
It has the name of a big company in the capital on it. {w=0.3}It is not your envelope.

<!-- @id night2_008 -->
@choice
- "You left this here." -> @set trust.sena += 2; @set saw_letter = true; @jump #letter_told
- Say nothing, and move the mug back onto it -> @set saw_letter = true; @jump #letter_kept

## letter_told

<!-- @id night2_009 -->
**Sena** (tired, voice=sena_021): I didn't leave it. I put it there so I'd have to look at it.

<!-- @id night2_010 -->
**Sena** (normal, voice=sena_022): They want me on Monday. Forty floors, all glass. They have a transmitter the size of a refrigerator, and nobody has ever hit it with a spanner.

<!-- @id night2_011 -->
"That sounds good," you say.

<!-- @id night2_012 -->
**Sena** (tired, voice=sena_023): Doesn't it.

@jump #midnight

## letter_kept

<!-- @id night2_013 -->
You put the mug back, exactly on the ring. {w=0.4}When you look up, she has seen it. Neither of you says so.

@jump #midnight

## midnight

@se switch
@prop onair_lit "The lamp, lit" at=(0.5, 0.14) size=0.12
@if style == "warm"
<!-- @id night2_014 -->
"Good evening. It is raining here, and I expect it is raining on you. {w=0.3}Wind southwest, five. Sea rising. Visibility moderate."
@else
<!-- @id night2_015 -->
"This is Cape Merrow Radio, on thirteen-ten. The weather at midnight. Wind southwest, five. Sea rising. Visibility moderate."
@endif

@se switch
@prop onair_lit clear
@se static

<!-- @id night2_016 -->
**Iwao** (voice=iwao_006): Merrow, this is Halcyon. Eleven miles, two on board, both of us wet. All well.

<!-- @id night2_017 -->
@choice
- "You should come in, Captain." -> @set trust.iwao += 1; @jump #comein
- "All well, Halcyon. Good night." -> @jump #mast
- "Why do you call every night?" [if: trust.iwao >= 2] -> @set trust.iwao += 2; @set knows_why = true; @jump #why

## comein

<!-- @id night2_018 -->
**Iwao** (voice=iwao_007): In this? {w=0.3}Child, this is only weather. When it's more than weather, I'll tell you.

@jump #mast

## why | Why He Calls

<!-- @id night2_019 -->
For a while there is only rain, on his side and on yours.

<!-- @id night2_020 -->
**Iwao** (voice=iwao_008): When I was seventeen there was a night with no weather in it at all, only wind. We had thirty-one boats out. {w=0.5}There was an operator up there then. A girl, not much older than I was.

<!-- @id night2_021 -->
**Iwao** (voice=iwao_009): She read us the tide, all night. Every five minutes, how high it stood at the bar. That's how we knew when to cross. She brought in thirty.

<!-- @id night2_022 -->
**Iwao** (voice=iwao_010): And we came in last. Our set was broken. We could hear her, but she couldn't hear us. {w=0.6}She kept asking. "Halcyon, Halcyon, is anybody there?"

<!-- @id night2_023 -->
"And then?"

<!-- @id night2_024 -->
**Iwao** (voice=iwao_011): Then the sea took the wall below the station, and she stopped. {w=0.8}So I call. Every night. All well. In case it gets through.

<!-- @id night2_025 -->
You do not say anything. Then you remember to let go of the button.

@set persistent.knows_halcyon = true
@jump #mast

## mast | The Loose Cable

@se thunder
@camera shake=0.5(0.4s)
<!-- @id night2_026 -->
The lights go down and come up again. Outside, the long note jumps, and is suddenly much too high.

<!-- @id night2_027 -->
**Sena** (worried, voice=sena_024): That's the north stay. {w=0.3}I have to go up.

<!-- @id night2_028 -->
@choice
- "I'll hold the lamp." -> @set trust.sena += 2; @jump #hold
- "I'll stay with the boats." -> @set trust.iwao += 1; @jump #stay

## hold | On the Mast

@stop bgs:hum fade=0.5s
@bgm storm fade=1s volume=0.7
@bg mast_rain "The lattice mast from below, rain, the red lamp far up" transition=wipe_left(0.6s) wait
@hide all
@fx rain intensity=0.8 duration=0.5s

<!-- @id night2_029 -->
The hill is all water and wind. You stand at the foot of the mast with the big torch in both hands, and she goes up into the light as if it were a stairwell.

<!-- @id night2_030 -->
**Sena** (voice=sena_025): Higher! {w=0.3}No, not at me! At where I'm going!

<!-- @id night2_031 -->
You learn something about light then. {w=0.4}You hold it above her, one bar, always one bar above her hands.

@cg mast_lamp "Sena on the mast beside the red lamp, the rain lit red around her" transition=dissolve(0.8s)
<!-- @id night2_032 -->
Up beside the red lamp she is very small. She leans out over nothing, puts her whole back into it, and the note comes down, and down, until it is right.

<!-- @id night2_033 -->
She does not come down at once. She stays up there and looks at something you cannot see.

@bg studio_rain transition=dissolve(1s) wait
@fx rain duration=0.5s clear
@show sena/smile at=far_right enter=fade(0.5s)
@bgm night fade=2s volume=0.6

<!-- @id night2_034 -->
**Sena** (smile, voice=sena_026): You can see eleven harbors from there. I counted. I always count.

<!-- @id night2_035 -->
**Sena** (tired, voice=sena_027): Forty floors, and I bet you can't see one.

@jump #listen

## stay

@hide sena exit=slide_right(0.4s)
<!-- @id night2_036 -->
You sit with the receiver and call the boats, one after the other. Marigold. Second Chance. Halcyon. They all answer. {w=0.3}Each of them sounds surprised to be asked.

<!-- @id night2_037 -->
**Iwao** (voice=iwao_012): You're doing the round. {w=0.3}Nobody's done the round since... Well. Good.

<!-- @id night2_038 -->
The note on the mast comes down, slowly, and is right again. When Sena comes in she is all water, and she does not say how it was.

@show sena/tired at=far_right enter=slide_right(0.4s)
@jump #listen

## listen | After Two

<!-- @id night2_039 -->
**Sena** (tired, voice=sena_028): Wake me at four. Or if it sings.

@hide sena exit=fade(0.6s)

@if pages > 0
<!-- @id night2_040 -->
You have been waiting for this. {w=0.3}The dial is under your hand before she is asleep.
@else
<!-- @id night2_041 -->
The rain has washed the air. The dial turns more easily tonight.
@endif

<!-- @id night2_042 -->
@call ui:Tuner(night=2) -> heard

@if heard == "numbers"
@jump #numbers
@elif heard == "music"
@jump #music
@elif heard == "ship"
@jump #ship
@else
@jump #nothing
@endif

## numbers

@set trust.vesper += 1
@set pages += 1
@bgm numbers fade=2s volume=0.5
@fx vignette intensity=0.6 duration=1s

<!-- @id night2_043 -->
**Vesper** as "A voice" (voice=vesper_002): Four point nine. {w=0.5}Five point one, and still rising. {w=0.5}Don't cross yet. Please don't cross yet.

<!-- @id night2_044 -->
This time you do not reach for the button. You only listen, as carefully as she reads.

@if pages > 1
<!-- @id night2_045 -->
They are the same kind of numbers as last night. {w=0.3}You lay the two pages side by side. They go up.
@endif

<!-- @id night2_046 -->
**Vesper** as "A voice" (voice=vesper_003): If somebody is there, you needn't say anything. {w=0.5}I'll know. The line gets warmer.

<!-- @id night2_047 -->
@choice
- Say nothing, and stay -> @set trust.vesper += 1; @jump #stayed
- "I'm here." -> @jump #spoke

## stayed

<!-- @id night2_048 -->
You stay until the window turns grey. She never says it, but after a while she reads more slowly, like somebody who has sat down.

@fx vignette duration=1s clear
@jump #end

## spoke

<!-- @id night2_049 -->
You say it before you have pressed the button. You press it, and say it again.

<!-- @id night2_050 -->
There is a breath. Then only rain.

@fx vignette duration=1s clear
@jump #end

## music

@set trust.sena += 1
@bgm radio fade=1s volume=0.6
<!-- @id night2_051 -->
The orchestra again, or its cousin. You turn it low and put the headphones on the desk, beside where she sleeps, so that it is a very small orchestra, in a very small hall.

@jump #end

## ship

@set trust.iwao += 1
<!-- @id night2_052 -->
**Iwao** (voice=iwao_013): Still up?

<!-- @id night2_053 -->
"Still up."

<!-- @id night2_054 -->
**Iwao** (voice=iwao_014): The cat says it'll clear by Sunday. {w=0.3}The cat is usually wrong.

@jump #end

## nothing

<!-- @id night2_055 -->
Tonight even the noise is wet. {w=0.3}You listen to it anyway, and at some point you notice that you have been listening for something.

@jump #end

## end

@stop bgs:rain fade=2s
@show sena/normal at=far_right enter=fade(0.5s)
<!-- @id night2_056 -->
**Sena** (normal, voice=sena_029): Four o'clock. {w=0.3}Did anything happen?

@if heard == "numbers"
<!-- @id night2_057 -->
"Thirteen-ten isn't the end of the dial," you say. {w=0.3}She looks at you a moment too long. "No," she says. "It isn't."
@else
<!-- @id night2_058 -->
"Weather," you say.
@endif

@bg shore_dawn transition=dissolve(1.4s) wait
@hide all
@jump night3#start
