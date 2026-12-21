# DESIGN.md — LUMON Marketing & Email

## 1. Brand Identity

**LUMON — Contemporary Editorial Commerce.**

LUMON is a modern neighborhood marketplace connecting customers, local businesses, and delivery partners.

The design identity combines electric ultramarine, refined neutral surfaces, confident typography, tactile commercial photography, and experimental editorial composition.

LUMON must feel like a recognizable consumer brand, not a generic technology startup or conventional food delivery template.

**Core philosophy: Originality through composition, not decoration.**

Preserve LUMON's established visual identity while introducing more compelling, distinctive, and visually sophisticated art direction.

This design system must not trigger unrelated changes to existing application layouts, components, navigation, APIs, or business logic.

---

## 2. Original Brand Palette

### Primary identity

| Token | HEX | Purpose |
|---|---|---|
| Electric Ultramarine | `#4166F5` | Primary brand identity, CTAs and recognizable accents |
| Midnight Ink | `#111525` | Primary typography, dark canvases |
| Mineral White | `#F5F5F0` | Light editorial backgrounds |
| Pure White | `#FFFFFF` | Content surfaces and button text |
| Action Blue | `#365BE3` | Accessible blue action text on light backgrounds |
| Soft Indigo | `#E8EDFF` | Quiet accent surfaces |
| Cool Mist | `#EEF0F6` | Secondary surfaces and resting states |
| Muted Ink | `#5D6374` | Secondary copy |
| Oat Blue Border | `#D9DDE7` | Subtle boundaries |

### Dark identity

| Token | HEX |
|---|---|
| Background | `#111525` |
| Surface | `#191E2F` |
| Elevated Surface | `#232A3F` |
| Primary Blue | `#4166F5` |
| Interactive Highlight | `#A5B5FF` |
| Foreground | `#F5F5F0` |
| Secondary Text | `#BCC3D8` |
| Border | `#394158` |

### Color principles

- Ultramarine is the recognizable brand anchor, not an obligation to color every component blue.
- Large neutral areas create tension and give the blue greater impact.
- Dark compositions are permitted when they serve the creative concept.
- Use light and dark canvases intentionally rather than alternating backgrounds mechanically.
- Natural colors from food photography are encouraged.
- Do not force photographs into monochromatic blue treatments.
- Do not introduce terracotta, electric lime, or unrelated colors as replacement brand accents.
- Status, warning, error, and success colors must remain semantically distinct from the brand palette.
- Verify WCAG contrast for real text and controls.

**A design can be unmistakably LUMON without covering the entire composition in blue.**

---

## 3. Creative Direction

### Experimental Editorial Commerce

Create layouts that feel professionally art-directed rather than automatically assembled.

Draw inspiration from:

- Independent contemporary design studios.
- Premium consumer brand campaigns.
- Experimental editorial magazines.
- Architectural typography.
- Sophisticated food photography.
- Contemporary product advertising.
- Distinctive cultural publications.

References establish a quality benchmark, never a composition to reproduce.

### Mandatory creative variation

Do not reuse the same composition across unrelated campaigns.

Explore different visual approaches when appropriate:

**01 — Monumental Product**

One real product occupies the central visual field with dramatic scale, authentic light, and generous negative space.

**02 — Asymmetric Editorial**

Typography and imagery occupy deliberately unequal visual regions. Cropping and alignment create character.

**03 — Typographic Campaign**

Typography becomes the primary visual subject. Photography supports the message rather than competing with it.

**04 — Physical Still Life**

Real food, packaging, and objects form a sophisticated photographic composition with believable textures and shadows.

**05 — Minimal Brand Moment**

A small number of carefully selected elements, with exceptional spacing, hierarchy, and contrast.

**06 — Cinematic Detail**

Macro photography, tightly controlled framing, material detail, and realistic lighting create emotional impact.

These are creative possibilities, not fixed templates.

Do not cycle through them mechanically.

Every campaign needs its own creative idea.

---

## 4. Typography

Typography should establish a memorable and consistent brand character.

### Principles

- Strong editorial hierarchy.
- Large, confident headlines.
- Carefully controlled tracking.
- Meaningful variation between headline and body scale.
- Readable body copy.
- Intentional line breaks.
- Distinctive but restrained typography treatments.

Use the currently approved LUMON font assets where established. The existing web implementation uses Manrope for marketing; do not silently replace it with Outfit or another arbitrary font.

Alternative editorial display treatments require deliberate design approval rather than automatic font substitution.

### Avoid

- Generic centered hero headings.
- Identical text scales across all campaigns.
- Heavy condensed typography without a reason.
- Artificial gradient text.
- Excessive uppercase copy.
- Arbitrary letter spacing.
- Overdesigned paragraphs.

Typography must be a deliberate part of the composition, not the last element placed.

---

## 5. Photography and Art Direction

### Photography first

Visual content must look like professional commercial photography.

Prioritize:

- Authentic food textures.
- Natural material imperfections.
- Realistic shadows.
- Carefully directed studio or environmental lighting.
- Convincing surface contact.
- Sophisticated camera perspectives.
- Accurate product proportions.
- Honest food presentation.
- Distinctive photographic crops.

### Product photography is not decoration

Products should have meaningful visual presence.

Avoid:

- Generic floating product cutouts.
- Repeated peach or colored circles behind every item.
- Fake 3D objects.
- Incoherent food textures.
- Impossible reflections.
- Synthetic packaging typography.
- AI-generated people or crowds.
- Repetitive photography compositions.

Do not fabricate real merchant products, discounts, or prices.

Marketing may use clearly editorial conceptual imagery, but should never misrepresent a specific product listing.

---

## 6. Composition and Layout

**Do not enforce one universal hero layout.**

Preserve the existing functional structure of published screens, but allow variation in new campaign and marketing artwork.

Explore:

- Unequal visual columns.
- Large-scale photographic framing.
- Intentional overlapping editorial elements.
- Controlled negative space.
- Strong spatial contrast.
- Horizontal and vertical composition.
- Edge cropping.
- Visual focal points away from the center.
- Full-width typography when appropriate.
- Unconventional but readable image placement.

### Component restraint

Rounded corners, borders, and surfaces must be used intentionally.

Do not automatically place every piece of content inside a card.

Do not fill every section with another container.

Allow typography and photography to carry the design.

One high-quality composition is preferable to five ordinary components.

### Existing UI preservation

These creative principles do not authorize changing functional navigation, forms, checkout, product cards, merchant tools, or driver flows.

Marketing creativity must remain distinct from core product interaction requirements.

---

## 7. Email Design

Email is a separate implementation environment.

### Technical foundation

- Maximum main container width: 600px.
- Responsive layouts for small screens.
- Table-based structure where necessary for email-client compatibility.
- Explicit image dimensions and alternative text.
- Hosted fonts are progressive enhancement only.
- Safe fallback typography.
- Inline critical styling.
- Accessible contrast.
- Clear CTA and reliable tap targets.
- No animation-dependent content.

### Editorial approach

Email should retain the sophistication of the marketing identity without relying on complex browser-only effects.

Avoid repetitive promotional email templates.

Vary the visual hierarchy according to the message:

- Product announcement.
- Merchant onboarding.
- Order communication.
- Neighborhood campaign.
- Seasonal promotion.
- Platform update.

Transactional emails must prioritize factual clarity and reliability over experimentation.

Never hide order totals, payment status, fees, or critical delivery information behind decorative treatments.

---

## 8. Web Motion

Motion should feel sophisticated, subtle, and purposeful.

Use motion to reinforce:

- Visual hierarchy.
- Transition continuity.
- Product discovery.
- Image reveals.
- Navigation feedback.
- Spatial relationships.

Avoid constant motion, excessive parallax, unnecessary floating objects, and decorative animations without user value.

Prefer transform and opacity animations.

Honor `prefers-reduced-motion`.

Never make important information dependent on animation.

---

## 9. Anti-Generic Design Rules

The following are not acceptable as default creative solutions:

- Repeating the same hero composition.
- Three equal-sized feature cards.
- Overuse of rounded rectangles.
- Generic blue gradient backgrounds.
- Floating mobile mockups without a concept.
- Identical product arrangements.
- Excessive pill labels.
- Stock photography with artificial expressions.
- Random abstract decorations.
- Unnecessary glowing effects.
- Fake statistics or testimonials.
- Template-like SaaS visual language.
- Recoloring generic templates and calling them original.

**Brand consistency must not become visual repetition.**

A strong identity establishes recognizable characteristics without forcing every campaign to look identical.

---

## 10. Creative Quality Standard

Before approving a design, evaluate it against these questions:

1. Does this composition have a recognizable visual idea?
2. Does it look specifically designed for LUMON?
3. Is the photography convincing and professionally directed?
4. Is the hierarchy immediately clear?
5. Does the typography contribute to the identity?
6. Is Ultramarine used intentionally rather than excessively?
7. Does the design avoid default AI-generated composition patterns?
8. Is it distinguishable from recent LUMON campaigns?
9. Does it work on mobile?
10. Does it remain commercially useful and accessible?

If the result looks like a generic template with LUMON colors applied, the design has failed.

**Final principle:**

LUMON should be recognizable because of its creative confidence, distinctive composition, authentic imagery, typography, and consistent brand identity — not because every design uses the same colored buttons, circles, cards, and layouts.
