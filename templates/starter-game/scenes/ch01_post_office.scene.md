---
id: ch01_post_office
title: The Last Day of the Post Office
chapter: 1
---

## start | Closing Time

@bg post_office "Small hilltop post office, late afternoon light through tall windows, half-packed crates" transition=fade_black(1.2s) wait
@bgm evening fade=2s volume=0.8 loop_start=28.5714 loop_end=51.4286
@bgs air wind fade=2s volume=0.35

The post office on Lantern Hill closes today. Not for the night. For good.

@if persistent.evenings > 0
You have been here before, on an evening just like this one. The light has not moved.
@endif

@se door
@show rin/normal enter=slide_right(0.4s)

**Rin** (normal): You came. {w=0.3}I had you down as somebody who'd {wave}mean{/wave} to come.

**Rin** (smile): The register needs a name for today's helper. Write it properly; it's the last page.

@call ui:NameInput(default="Yuma", maxLength=12) -> player.name
@se paper

**Rin** (normal): "{{player.name}}." {w=0.4}Good. {speed=0.5}Now you're part of its history.{/speed}

@show haru/normal at=right enter=slide_left(0.4s)

**Haru** (normal): Forty years, and the last page gets the best handwriting. That seems fair.

**Rin** (normal): Haru, sit down. We'll do the shelves.

**Haru** (laugh): Yes, {ruby:postmaster|boss}.

@hide haru exit=fade(0.4s)

You take the crates by the window. Rin takes the shelves nobody has moved since before either of you was born.

@camera zoom=1.15 pan=(-0.05, 0) duration=0.8s

**Rin** (normal): This one's stuck. If I pull a little... {do: @camera shake=0.7(0.5s); @se door}{shake}harder—{/shake}

@camera reset duration=0.6s
@se paper
@show rin/surprised

**Rin** (surprised): Something was behind it.

A single envelope. No stamp, no sender. The address is one line, in brown ink: {color=#fcd34d}To whoever stays last.{/color}

**Rin** (shy): Technically, that's us.

@choice
- Read it together -> @set affection.rin += 2; @set read_letter = true; @jump #read
- Leave it sealed, and put it in the last mailbag -> @set affection.rin += 1; @jump #sealed

## read | To Whoever Stays Last

@se paper
@mode nvl
@fx sepia intensity=0.7 duration=0.8s
@fx vignette intensity=0.6 duration=0.8s

Dear whoever stays last,

I built this place because the hill had no lamp. The post was an excuse. People will climb a long way for a letter, and then they are here, and it is evening, and somebody says: {w=0.4}look.

If you are reading this, the letters have stopped. That is all right. They were never the point.

Leave the lamp on for as long as you can stand to. {w=0.3}Then go home together.

@mode adv
@fx sepia duration=0.6s clear
@fx vignette duration=0.6s clear
@show rin/shy

**Rin** (shy): ...{w=0.5}"Together." {w=0.3}He underlined it.

**Rin** (smile): I'm keeping this. {nw}

**Rin** (smile): We're keeping this.

@jump ch02_dusk#start

## sealed | Some Things Stay Sealed

You turn it over once and slide it into the canvas bag. It makes no sound at all.

**Rin** (normal): You didn't even hold it up to the light.

**Rin** (smile): It isn't ours to open, is it. {w=0.3}It's for whoever stays {wave}last.{/wave}

**Rin** (sad): And I have a train.

@jump ch02_dusk#start
