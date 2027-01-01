# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::ColorType do
  let(:geometry) do
    {
      rgba8: [4, 4, 8],
      rgb8: [3, 3, 8],
      indexed8: [1, 1, 8],
      gray8: [1, 1, 8],
      gray_alpha8: [2, 2, 8],
      rgba16: [8, 4, 16],
      rgb16: [6, 3, 16],
      gray16: [2, 1, 16],
      gray_alpha16: [4, 2, 16],
      cmyk8: [4, 4, 8],
    }
  end
  let(:labels) do
    {
      rgba8: "RGBA-8",
      rgb8: "RGB-8",
      indexed8: "indexed-8",
      gray8: "gray-8",
      gray_alpha8: "gray+alpha-8",
      rgba16: "RGBA-16",
      rgb16: "RGB-16",
      gray16: "gray-16",
      gray_alpha16: "gray+alpha-16",
      cmyk8: "CMYK-8",
    }
  end

  it "names every ColorType variant as a Symbol" do
    expected = %i[rgba8 rgb8 indexed8 gray8 gray_alpha8
                  rgba16 rgb16 gray16 gray_alpha16 cmyk8]
    constants = %i[RGBA8 RGB8 INDEXED8 GRAY8 GRAY_ALPHA8
                   RGBA16 RGB16 GRAY16 GRAY_ALPHA16 CMYK8]
    actual = constants.map { |name| described_class.const_get(name) }

    expect(actual).to eq(expected)
  end

  it "reports bytes per pixel, channels and channel bits" do
    geometry.each do |color_type, (bytes, channels, bits)|
      expect(described_class.bytes_per_pixel(color_type)).to eq(bytes)
      expect(described_class.channels(color_type)).to eq(channels)
      expect(described_class.channel_bits(color_type)).to eq(bits)
    end
  end

  it "reports the LossReport label and whether a layout is indexed" do
    labels.each do |color_type, label|
      indexed = color_type == :indexed8
      expect(described_class.label(color_type)).to eq(label)
      expect(described_class.indexed?(color_type)).to eq(indexed)
      expect(described_class.is_indexed?(color_type)).to eq(indexed)
    end
  end

  it "accepts Strings and Rust variant spellings" do
    expect(described_class.bytes_per_pixel("GrayAlpha16")).to eq(4)
    expect(described_class.channels("gray-alpha-16")).to eq(2)
    expect(described_class.channel_bits("gray+alpha-16")).to eq(16)
    expect(described_class.label("CMYK8")).to eq("CMYK-8")
    expect(described_class.indexed?("Indexed8")).to be(true)
  end

  it "rejects unknown color type names and non-name arguments" do
    expect { described_class.label(:royal) }
      .to raise_error(ArgumentError, /unknown color_type "royal"/)
    expect { described_class.channels("cmyk") }
      .to raise_error(ArgumentError, /unknown color_type "cmyk"/)
    expect { described_class.bytes_per_pixel(3) }
      .to raise_error(TypeError, /color_type must be a String or Symbol/)
  end
end
