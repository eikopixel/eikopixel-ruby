# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::Surface do
  let(:profile) do
    Eikopixel::IccProfile.named("sRGB IEC61966-2.1", [0xde, 0xad])
  end
  let(:surface) { described_class.from_gray16(1, 1, [0, 1]) }

  describe "ICC profile" do
    it "defaults to no profile" do
      expect(surface.icc_profile).to be_nil
    end

    it "returns a new surface carrying the profile, leaving the original" do
      profiled = surface.with_icc_profile(profile)

      expect(profiled).not_to be(surface)
      expect(profiled.icc_profile).to eq(profile)
      expect(profiled.icc_profile).not_to be(profile)
      expect(surface.icc_profile).to be_nil
    end

    it "keeps the layout and pixels of the original surface" do
      profiled = surface.with_icc_profile(profile)

      expect(profiled.color_type).to eq(:gray16)
      expect(profiled.color_space).to eq(:gray)
      expect(profiled.stride).to eq(surface.stride)
      expect(profiled.pixels).to eq(surface.pixels)
      expect(profiled.palette).to eq(surface.palette)
    end

    it "accepts an icc_profile keyword in Surface.new" do
      built = described_class.new(
        width: 1, height: 1, stride: 4, pixels: "\x00" * 4,
        icc_profile: profile
      )

      expect(built.icc_profile).to eq(profile)
      expect(built.color_type).to eq(:rgba8)
    end

    it "compares surfaces including their ICC profile" do
      profiled = surface.with_icc_profile(profile)
      same = surface.with_icc_profile(
        Eikopixel::IccProfile.named("sRGB IEC61966-2.1", [0xde, 0xad]),
      )
      other = surface.with_icc_profile(Eikopixel::IccProfile.new([0xde, 0xad]))

      expect(profiled).to eq(same)
      expect(profiled.hash).to eq(same.hash)
      expect(profiled).not_to eq(surface)
      expect(profiled).not_to eq(other)
    end

    it "includes the profile in inspect" do
      profiled = surface.with_icc_profile(profile)

      expect(profiled.inspect).to eq(
        "#<Eikopixel::Surface width=1 height=1 stride=2 color_type=gray16 " \
        "color_space=gray icc_profile=" \
        "#<Eikopixel::IccProfile name=\"sRGB IEC61966-2.1\" data=2 bytes>>",
      )
    end

    it "rejects non-profile values and nil in with_icc_profile" do
      expect { surface.with_icc_profile("sRGB") }
        .to raise_error(TypeError, /profile must be a Eikopixel::IccProfile/)
      expect { surface.with_icc_profile(nil) }
        .to raise_error(TypeError, /profile must be a Eikopixel::IccProfile/)
    end

    it "rejects a non-profile icc_profile in Surface.new" do
      expect do
        described_class.new(width: 1, height: 1, stride: 4,
                            pixels: "\x00" * 4, icc_profile: "sRGB")
      end.to raise_error(TypeError,
                         /icc_profile must be a Eikopixel::IccProfile/)
    end

    it "keeps the profile when changing colour space" do
      profiled = surface.with_icc_profile(profile)
      recoloured = profiled.with_color_space(:unspecified)

      expect(recoloured.icc_profile).to eq(profile)
      expect(recoloured.color_space).to eq(:unspecified)
      expect(recoloured.color_type).to eq(:gray16)
    end
  end
end
