# Sky Lance

![Sky Lance logo](Sky_Lance_logo.gif)

**Download:** [Sky Lance 1.2.0](https://github.com/IsoFlare/SKY-LANCE/raw/main/sky_lance-1.2.0.smod)

Wear an Elytra, hold use with any spear, let go: you are flung forward in a spinning
Riptide-style launch. No water or rain needed. In flight, hold Attack or Use with a Lunge
spear and you keep dashing where you look. A native Starling mod by ISOFLARE.

Built for Minecraft 26.3 (Starling).

## How to use

1. Put on an Elytra that is not broken.
2. Take a spear (wooden, stone, copper, iron, golden, diamond or netherite) in either hand.
3. Hold use (on a phone, hold the Use button) until the spear is charged.
4. Aim where you want to go and let go.
5. Press jump in the air to start gliding.

You do not launch while riding, as a spectator, with a spear on its last point of
durability, or without a usable Elytra. Each launch costs the spear one durability
(not in creative). Hitting a mob or player during the spin damages it, like a Riptide
Trident.

## Keep flying: Lunge in the air

Put a spear with the **Lunge** enchantment in your main hand. While gliding (or flying in
creative):

- **Hold Attack** and you dash where you look at once, then twice a second for as long as you
  hold it.
- **Hold Use** and you dash the same way. Letting go then also gives the charged launch.
- **Tap** either button for one dash at a time.

With tap controls, a long press counts as holding Use.

The line over your hotbar shows `Sky Lance 1.2.0: lunge x1`, `x2` and so on. If a dash
is refused, the same line says why.

Each dash costs one durability and a little hunger (a quarter of a hunger point). Outside
creative you need at least 7 food points (3 and a half drumsticks). The game's own Lunge
still handles the ground.

Stacked launches and dashes top out at 3.5 blocks per tick (70 blocks a second), so your
device can keep loading the world.

## Speed

| Spear | Launch strength |
| --- | --- |
| Wooden, golden | 1.5 |
| Stone, copper | 2.0 |
| Iron, other mods' spears | 2.25 |
| Diamond | 2.75 |
| Netherite | 3.0 |

Each mid-air dash adds 0.458 per Lunge level (I, II, III).

## Multiplayer

The server needs the mod too. On a server without it, spears behave as usual.

## Changes in 1.2.0

- **Fixed:** launches and mid-air lunges did nothing on your own screen. The mod asked the
  game which way you were looking in a way it only answers on the world side, so it gave up
  silently. This affected 1.0.0 and 1.1.0.
- **Fixed:** the spin's checks for walls and spectators got no answer on your screen either.
- **New:** hold the button to keep dashing.

## Credits

The idea follows the Fabric mod UsefulSpear by Nouridin. Sky Lance is written from
scratch: it contains none of that mod's code or assets.

## Testing

The code has automated tests for its rules and maths, and its calls into the game were
checked against the game's own source. Version 1.2.0 has not been played in game yet.
