# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::Surface do
  let(:layouts) do
    {
      from_rgba8: [:rgba8_pixels, :rgba8, 4],
      from_rgb8: [:rgb8_pixels, :rgb8, 3],
      from_gray8: [:gray8_pixels, :gray8, 1],
      from_gray_alpha8: [:gray_alpha8_pixels, :gray_alpha8, 2],
      from_rgba16: [:rgba16_pixels, :rgba16, 8],
      from_rgb16: [:rgb16_pixels, :rgb16, 6],
      from_gray16: [:gray16_pixels, :gray16, 2],
      from_gray_alpha16: [:gray_alpha16_pixels, :gray_alpha16, 4],
      from_cmyk8: [:cmyk8_pixels, :cmyk8, 4],
    }
  end

  describe "pixel accessors and pixels_as" do
    it "returns packed pixels through each accessor and pixels_as" do
      layouts.each do |constructor, (accessor, type, bytes_per_pixel)|
        pixels = (0...bytes_per_pixel).to_a.pack("C*")
        surface = described_class.public_send(constructor, 1, 1, pixels)
        label = Eikopixel::ColorType.label(type)

        expect(surface.public_send(accessor)).to eq(pixels)
        expect(surface.pixels_as(type)).to eq(pixels)
        expect(surface.pixels_as(label)).to eq(pixels)
      end
    end

    it "returns the palette indices from indexed8_pixels and pixels_as" do
      surface = described_class.from_indexed8(2, 1, [0, 1], [])

      expect(surface.indexed8_pixels).to eq("\x00\x01".b)
      expect(surface.pixels_as(:indexed8)).to eq("\x00\x01".b)
    end

    it "raises LossError when pixels_as names another layout" do
      surface = described_class.from_rgba8(1, 1, [1, 2, 3, 4])

      expect { surface.pixels_as(:gray8) }
        .to raise_error(Eikopixel::LossError,
                        /surface colour type Rgba8 is not gray-8/)
    end

    it "raises LossError from every layout accessor on a mismatch" do
      surface = described_class.from_gray8(1, 1, [7])
      accessors = layouts.values.map(&:first) - [:gray8_pixels]

      accessors.each do |accessor|
        expect { surface.public_send(accessor) }
          .to raise_error(Eikopixel::LossError)
      end
      expect(surface.gray8_pixels).to eq("\x07".b)
    end

    it "rejects unknown names and non-name arguments in pixels_as" do
      surface = described_class.from_rgba8(1, 1, [1, 2, 3, 4])

      expect { surface.pixels_as(:bogus) }
        .to raise_error(ArgumentError, /unknown color_type "bogus"/)
      expect { surface.pixels_as(3) }
        .to raise_error(TypeError, /color_type must be a String or Symbol/)
    end
  end

  describe "pixel readers" do
    it "reads an RGBA-8 pixel as four channels" do
      surface = described_class.from_rgba8(2, 1, [1, 2, 3, 4, 5, 6, 7, 8])

      expect(surface.rgba8_at(0, 0)).to eq([1, 2, 3, 4])
      expect(surface.rgba8_at(1, 0)).to eq([5, 6, 7, 8])
    end

    it "reads an RGBA-16 pixel as four big-endian channels" do
      surface = described_class.from_rgba16(1, 1, [1, 2, 3, 4, 5, 6, 7, 8])

      expect(surface.rgba16_at(0, 0)).to eq([0x0102, 0x0304, 0x0506, 0x0708])
    end

    it "raises LossError when a pixel coordinate is out of bounds" do
      surface = described_class.from_rgba8(2, 1, [0] * 8)

      expect { surface.rgba8_at(2, 0) }
        .to raise_error(Eikopixel::LossError,
                        /pixel \(2, 0\) out of bounds for 2x1 surface/)
      expect { surface.rgba16_at(0, 0) }
        .to raise_error(Eikopixel::LossError, /is not RGBA-16/)
    end

    it "raises LossError when reading a pixel from another layout" do
      gray = described_class.from_gray8(1, 1, [7])

      expect { gray.rgba8_at(0, 0) }
        .to raise_error(Eikopixel::LossError, /is not RGBA-8/)
    end

    it "validates pixel coordinate arguments" do
      surface = described_class.from_rgba8(1, 1, [1, 2, 3, 4])

      expect { surface.rgba8_at(-1, 0) }
        .to raise_error(ArgumentError,
                        /x must be an Integer in 0\.\.4294967295/)
      expect { surface.rgba8_at("0", 0) }
        .to raise_error(TypeError, /x must be an Integer/)
      expect { surface.rgba16_at(0, "0") }
        .to raise_error(TypeError, /y must be an Integer/)
    end
  end
end
