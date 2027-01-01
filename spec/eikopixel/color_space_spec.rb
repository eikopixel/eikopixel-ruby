# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::ColorSpace do
  let(:surface) { Eikopixel::Surface.from_gray16(1, 1, [0, 1]) }

  it "names every ColorSpace variant as a Symbol" do
    expect(described_class.constants(false).sort)
      .to eq(%i[CMYK GRAY SRGB UNSPECIFIED])
    expect(described_class::SRGB).to eq(:srgb)
    expect(described_class::GRAY).to eq(:gray)
    expect(described_class::CMYK).to eq(:cmyk)
    expect(described_class::UNSPECIFIED).to eq(:unspecified)
  end

  it "returns a copy with the new colour space and leaves the original" do
    recoloured = surface.with_color_space(:unspecified)

    expect(recoloured).not_to be(surface)
    expect(recoloured.color_space).to eq(:unspecified)
    expect(recoloured.color_type).to eq(:gray16)
    expect(recoloured.pixels).to eq(surface.pixels)
    expect(surface.color_space).to eq(:gray)
  end

  it "accepts Symbols, Strings and Rust variant names" do
    expect(surface.with_color_space("CMYK").color_space).to eq(:cmyk)
    expect(surface.with_color_space(:gray).color_space).to eq(:gray)
    expect(surface.with_color_space("Srgb").color_space).to eq(:srgb)
    expect(surface.with_color_space("unspecified").color_space)
      .to eq(:unspecified)
  end

  it "rejects unknown colour spaces and non-name arguments" do
    expect { surface.with_color_space(:adobe) }
      .to raise_error(ArgumentError, /unknown color_space "adobe"/)
    expect { surface.with_color_space(3) }
      .to raise_error(TypeError, /color_space must be a String or Symbol/)
  end

  it "accepts every ColorSpace symbol in Surface.new" do
    %i[srgb gray cmyk unspecified].each do |space|
      built = Eikopixel::Surface.new(
        width: 1, height: 1, stride: 4, pixels: "\x00" * 4,
        color_space: space
      )

      expect(built.color_space).to eq(space)
    end
  end
end
