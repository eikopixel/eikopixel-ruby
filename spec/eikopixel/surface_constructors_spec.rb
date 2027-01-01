# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::Surface do
  let(:constructors) do
    {
      from_rgba8: [:rgba8, :srgb, 4],
      from_rgb8: [:rgb8, :srgb, 3],
      from_gray8: [:gray8, :gray, 1],
      from_gray_alpha8: [:gray_alpha8, :gray, 2],
      from_rgba16: [:rgba16, :srgb, 8],
      from_rgb16: [:rgb16, :srgb, 6],
      from_gray16: [:gray16, :gray, 2],
      from_gray_alpha16: [:gray_alpha16, :gray, 4],
      from_cmyk8: [:cmyk8, :cmyk, 4],
    }
  end

  describe "packed constructors" do
    it "builds each layout with its colour type and space" do
      constructors.each do |constructor, (type, space, bytes_per_pixel)|
        pixels = (1..(2 * bytes_per_pixel)).map { |value| value % 256 }
        surface = described_class.public_send(constructor, 2, 1, pixels)

        expect(surface.color_type).to eq(type)
        expect(surface.color_space).to eq(space)
        expect(surface.stride).to eq(2 * bytes_per_pixel)
        expect(surface.pixels).to eq(pixels.pack("C*"))
        expect(surface.palette).to eq([])
      end
    end

    it "stores 16-bit channels big-endian" do
      pixels = (0..15).to_a
      surface = described_class.from_rgba16(2, 1, pixels)

      expect(surface.rgba16_at(0, 0)).to eq([0x0001, 0x0203, 0x0405, 0x0607])
      expect(surface.rgba16_at(1, 0)).to eq([0x0809, 0x0a0b, 0x0c0d, 0x0e0f])
      expect(surface.rgba16_pixels).to eq(pixels.pack("C*"))
    end

    it "accepts binary String pixel buffers" do
      pixels = "\x00\x01\x02\x03\x04\x05\x06\x07".b
      surface = described_class.from_rgba16(1, 1, pixels)

      expect(surface.pixels).to eq(pixels)
      expect(surface.pixels.encoding).to eq(Encoding::BINARY)
    end

    it "raises LossError with the layout label when a buffer is short" do
      short = [0] * 3

      constructors.each do |constructor, (type, _space, bytes_per_pixel)|
        expected = 2 * 2 * bytes_per_pixel
        expect { described_class.public_send(constructor, 2, 2, short) }
          .to raise_error(Eikopixel::LossError) do |error|
            expect(error.message)
              .to include(Eikopixel::ColorType.label(type),
                          "expects #{expected}")
            expect(error.report.entries.first.detail).to eq(error.message)
          end
      end
    end

    it "validates extents and pixel bytes" do
      expect { described_class.from_cmyk8(-1, 1, []) }
        .to raise_error(ArgumentError, /width must be an Integer/)
      expect { described_class.from_rgb16(1, 1, [256, 0, 0, 0, 0, 0]) }
        .to raise_error(ArgumentError,
                        /pixels must contain Integers in 0\.\.255/)
    end
  end

  describe ".from_indexed8" do
    let(:palette) do
      [
        Eikopixel::PaletteEntry.new(10, 20, 30, 255),
        Eikopixel::PaletteEntry.new(40, 50, 60, 128),
      ]
    end

    it "builds a tightly packed indexed-8 surface with its palette" do
      surface = described_class.from_indexed8(2, 1, "\x00\x01".b, palette)

      expect(surface.color_type).to eq(:indexed8)
      expect(surface.color_space).to eq(:srgb)
      expect(surface.stride).to eq(2)
      expect(surface.palette).to eq(palette)
      expect(surface.indexed8_pixels).to eq("\x00\x01".b)
    end

    it "accepts a byte Array and an empty palette" do
      surface = described_class.from_indexed8(1, 1, [0], [])

      expect(surface.indexed8_pixels).to eq("\x00".b)
      expect(surface.palette).to eq([])
    end

    it "rejects a palette that is not an Array of PaletteEntry" do
      expect { described_class.from_indexed8(1, 1, [0], nil) }
        .to raise_error(TypeError, /palette must be an Array/)
      expect { described_class.from_indexed8(1, 1, [0], [[1, 2, 3, 4]]) }
        .to raise_error(TypeError,
                        /palette\[0\] must be a Eikopixel::PaletteEntry/)
    end

    it "raises LossError when the index buffer is short" do
      expect { described_class.from_indexed8(2, 1, [0], []) }
        .to raise_error(
          Eikopixel::LossError,
          /indexed-8 surface of 2x1 expects 2 bytes, got 1/,
        )
    end
  end
end
