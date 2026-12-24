---
id: vesper
title: Past the End of the Dial
chapter: 4
---

## start | The Ninth of November

@bg studio_clear transition=fade_black(1.4s) wait
@hide all
@bgs hum hum fade=2s volume=0.25
@bgm night fade=3s volume=0.4
@show sena/tired at=far_right enter=fade(0.6s)

<!-- @id vesper_001 -->
On the last night all boats are in by eleven. There is nobody out there to read the weather to. {w=0.4}You read it anyway.

<!-- @id vesper_002 -->
**Sena** (tired, voice=sena_060): You've got that look. {w=0.3}Like a cable that sings sharp.

@if told_sena
<!-- @id vesper_003 -->
**Sena** (normal, voice=sena_061): You're going to go past the end of the dial.
@else
<!-- @id vesper_004 -->
You show her the pages then. {w=0.3}She reads them standing up, and after that she sits down.
@endif

<!-- @id vesper_005 -->
**Sena** (worried, voice=sena_062): The old set, the first one, is still in the wall behind the archive. They built around it. {w=0.4}It has the valves from back then. If anything can talk to her, that can.

<!-- @id vesper_006 -->
**Sena** (worried, voice=sena_063): I never dared switch it on. {w=0.5}I was afraid it would work.

@jump #wall

## wall | The First Set

@bg archive transition=dissolve(1s) wait
@show sena/worried at=far_right
@stop bgm fade=2s

<!-- @id vesper_007 -->
Behind the last shelf the boards come away with one hand. {w=0.4}There is a small desk, and a microphone like a flower, and a chair.

<!-- @id vesper_008 -->
It is the good chair. {w=0.3}Or it is the first good chair, and there has always been one.

@se switch
@bgs hum hum volume=0.5
<!-- @id vesper_009 -->
The valves take a whole minute. First they are nothing, then brown, then the color of tea with a lamp behind it.

<!-- @id vesper_010 -->
**Sena** (normal, voice=sena_064): I'll be next door. {w=0.4}I'll be right next door.

@hide sena exit=fade(0.8s)
@bgm numbers fade=4s volume=0.5
@fx vignette intensity=0.7 duration=2s

<!-- @id vesper_011 -->
You turn the dial to its end, and then you go on turning.

@cg vesper "A girl at an old microphone, made of light, stars where the wall should be" transition=dissolve(2.5s)
<!-- @id vesper_012 -->
**Vesper** as "A voice" (voice=vesper_005): Six point one. {w=0.5}Six point one. {w=0.6}...Oh. {w=0.6}The line's got warm.

<!-- @id vesper_013 -->
@choice
- "Good evening." -> @set trust.vesper += 1; @jump #evening
- "Can you hear me?" -> @jump #hear

## evening

<!-- @id vesper_014 -->
**Vesper** as "A voice" (voice=vesper_006): Good evening! {w=0.5}Nobody's said that all night. They all just say how far out they are.

@jump #talk

## hear

<!-- @id vesper_015 -->
**Vesper** as "A voice" (voice=vesper_007): A little. You sound as if you were in the next room. {w=0.5}The next room's the sea, though.

@jump #talk

## talk | The Evening Star

<!-- @id vesper_016 -->
"What's your name?"

<!-- @id vesper_017 -->
**Vesper** as "A voice" (voice=vesper_008): We're not supposed to say. {w=0.4}You can call me what you like, as long as you're quick, I've got to read again at five past.

<!-- @id vesper_018 -->
There is one star in the window that is not yours. It is very low, and very steady.

<!-- @id vesper_019 -->
"Vesper," you say.

<!-- @id vesper_020 -->
**Vesper** (voice=vesper_009): That's pretty. {w=0.4}That's the one you see first.

<!-- @id vesper_021 -->
**Vesper** (voice=vesper_010): Vesper, at the bar: six point one. {w=0.6}It hasn't changed for a long time now. I keep thinking it ought to change.

<!-- @id vesper_022 -->
@choice
- "How long have you been reading?" -> @set trust.vesper += 1; @jump #long
- "You can stop now. The storm is over." -> @jump #stop

## long

<!-- @id vesper_023 -->
**Vesper** (voice=vesper_011): Since ten. {w=0.6}It must be nearly four. {w=0.6}It's been nearly four for ever so long.

@jump #waiting

## stop

<!-- @id vesper_024 -->
**Vesper** (voice=vesper_012): Oh no. {w=0.4}No, I can't. There's one still out.

@jump #waiting

## waiting | One Still Out

<!-- @id vesper_025 -->
**Vesper** (voice=vesper_013): I've got thirty ticks. I like doing the ticks. {w=0.5}There's one without. They don't answer. I think their set's broken, or I think... {w=0.7}No. I think their set's broken.

<!-- @id vesper_026 -->
**Vesper** (voice=vesper_014): So somebody has to go on reading, you see. In case they can hear. {w=0.5}It'd be a dreadful thing, wouldn't it, if they could hear, and I'd stopped.

@if persistent.knows_halcyon
<!-- @id vesper_027 -->
You know this story. {w=0.4}You have heard it from the other end.
@endif

<!-- @id vesper_028 -->
@choice
- "The Halcyon came home." -> @jump #tell
- Read the numbers with her, until morning -> @jump #read
- Shout for Sena: wake the captain, patch his set through! [if: persistent.knows_halcyon && persistent.broadcasts > 0] -> @jump #patch

## tell

<!-- @id vesper_029 -->
**Vesper** (voice=vesper_015): That's kind of you. {w=0.6}But you'd say that, wouldn't you? I'd say it too, to somebody who was tired.

<!-- @id vesper_030 -->
**Vesper** (voice=vesper_016): I'd need to hear it from them.

@jump #read

## read | All the Numbers

<!-- @id vesper_031 -->
She reads, and you read after her. {w=0.4}Six point one. {w=0.3}Six point one. {w=0.4}After a while you no longer know which of you goes first.

<!-- @id vesper_032 -->
**Vesper** (voice=vesper_017): You read well. {w=0.5}You leave a gap.

@if style == "warm"
<!-- @id vesper_033 -->
**Vesper** (voice=vesper_018): You're the one who says good evening. {w=0.5}I heard that. On the first night. I thought: oh, somebody's come.
@endif

<!-- @id vesper_034 -->
The window goes grey. The star in it does not.

<!-- @id vesper_035 -->
**Vesper** (voice=vesper_019): They'll switch you off soon. {w=0.5}I can hear it in the line. Don't mind about me. I've got the numbers.

@stop bgm fade=3s
<!-- @id vesper_036 -->
At four Sena pulls the lever, and there is no voice any more, only the valves, that go from tea to brown to nothing.

@fx vignette duration=1s clear
@bg shore_dawn transition=dissolve(2s) wait
@bgm numbers fade=2s volume=0.5
@bgs sea sea fade=2s volume=0.4

<!-- @id vesper_037 -->
You buy a radio with your pay, a small one. You sleep by day now. {w=0.4}Past the end of the dial it is always ten to four, and there is always one still out.

<!-- @id vesper_038 -->
You are quite sure that you have forgotten something. {w=0.6}Something an old man said, or would have said, if you had asked him.

@set persistent.broadcasts += 1
@ending all_the_numbers "All the Numbers"

## patch | The Thirty-First

@bg archive transition=dissolve(0.6s) wait
@show sena/worried at=far_right enter=slide_right(0.3s)
@bgm morning fade=6s volume=0.4

<!-- @id vesper_039 -->
**Sena** (worried, voice=sena_065): The captain? It's half past three! {w=0.5}...Why am I arguing. Hold the line. Hold it, whatever you do!

@hide sena exit=slide_right(0.3s)
<!-- @id vesper_040 -->
You hold it. You read with her, six point one, six point one, and between the numbers you listen for a bicycle going down a hill.

<!-- @id vesper_041 -->
Three forty. {w=0.5}Three fifty. {w=0.7}"It has been nearly four for ever so long."

@se static
<!-- @id vesper_042 -->
A lamp jumps on the green receiver in the next room. Sena has put the two sets face to face, like people who ought to have been introduced long ago.

<!-- @id vesper_043 -->
**Iwao** (voice=iwao_034): Merrow? {w=0.5}The girl says I'm to say it. She says I'm to say it now. What's the matter up there?

@cg vesper "A girl at an old microphone, made of light, stars where the wall should be" transition=dissolve(1.5s)
<!-- @id vesper_044 -->
**Vesper** (voice=vesper_020): ...six point one. {w=0.4}Who's that? Who's that on the line?

<!-- @id vesper_045 -->
And on the other side, nobody says anything. {w=0.8}You have heard a great deal of silence in four nights. You have never heard one like this.

<!-- @id vesper_046 -->
**Iwao** (voice=iwao_035): {speed=0.5}Merrow, Merrow.{/speed} {w=0.6}{speed=0.5}This is Halcyon.{/speed}

<!-- @id vesper_047 -->
**Vesper** (voice=vesper_021): Oh...

<!-- @id vesper_048 -->
**Iwao** (voice=iwao_036): We heard you. {w=0.5}Every five minutes. We heard you the whole night. We couldn't answer. We came over the bar on six point one.

<!-- @id vesper_049 -->
**Iwao** (voice=iwao_037): I'm home. {w=0.7}I've been home for forty-four years, because you didn't stop. {w=0.7}Halcyon, alongside, all well.

@cg vesper_smile "The same girl, laughing, one hand over her mouth, the stars going pale" transition=dissolve(2s)
@se paper
<!-- @id vesper_050 -->
You hear a pencil. {w=0.6}It is a very small sound, a tick.

<!-- @id vesper_051 -->
**Vesper** (voice=vesper_022): Thirty-one. {w=0.8}Thirty-one in.

<!-- @id vesper_052 -->
**Vesper** (voice=vesper_023): What time is it, please?

<!-- @id vesper_053 -->
You look at the clock, and it moves.

<!-- @id vesper_054 -->
"Four o'clock," you say.

<!-- @id vesper_055 -->
**Vesper** (voice=vesper_024): Then I'm off. {w=0.6}Would you do the closing? I've never been any good at the closing.

@jump #signoff

## signoff | Good Night

@fx vignette duration=2s clear
@bg studio_dawn "The control room at sunrise, the window full of light" transition=dissolve(2s) wait
@hide all
@show sena/tired at=far_right enter=fade(0.8s)
@stop bgs:hum
@se switch
@prop onair_lit "The lamp, lit" at=(0.5, 0.14) size=0.12

<!-- @id vesper_056 -->
You put her page and yours together, and there is only one of them. {w=0.4}You press the button.

<!-- @id vesper_057 -->
"This is Cape Merrow Radio, on thirteen-ten, and a little past it."

<!-- @id vesper_058 -->
"The weather at four. Wind south, light. {w=0.4}Sea calm. {w=0.8}Visibility good."

<!-- @id vesper_059 -->
"All boats are in."

@if style == "warm"
<!-- @id vesper_060 -->
"Wherever you are: {w=0.4}somebody was awake here as well. {w=0.5}Good night."
@else
<!-- @id vesper_061 -->
You look at the sheet of paper. It ends there. {w=0.6}You go on. "Good night," you say. "Good night, good night."
@endif

@se switch
@prop onair_lit clear
<!-- @id vesper_062 -->
Sena has her hand on the lever, and the other over her eyes. {w=0.5}From the harbor comes a bicycle bell, and an old man who sings, and he is much too sharp.

<!-- @id vesper_063 -->
**Sena** (smile, voice=sena_066): Leave it. {w=0.4}Let it hum till somebody comes.

@set persistent.broadcasts += 1
@ending midnight_band "The Midnight Band"
