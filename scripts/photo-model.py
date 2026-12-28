#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""The ONNX files of the photo model.

Made with Python 3.12 and these packages (ADR 0012 applies when they are raised):
torch 2.16.0, segmentation-models-pytorch 0.6.0, onnx 1.24.0.

    photo-model.py export <weights.pth> <out.onnx>   the model freemapper downloads
    photo-model.py tiny <out.onnx>                   the model of the tests

The weights are FLAIR-INC_rgb_15cl_resnet34-unet of the IGN (licence Etalab 2.0),
https://huggingface.co/IGNF/FLAIR-INC_rgb_15cl_resnet34-unet . They are loaded with
`weights_only=True`, so a downloaded file runs no code.

Both models take `x` = (RGB - mean) / std with shape 1x3x512x512 and give `y`, 19 channels
of scores. The tiny model is one 1x1 convolution: red gives wood (channel 5), green open
land (channel 9), blue vineyard (channel 8), and white and black a class too, so that only
the no-data mask of freemapper leaves them empty.
"""

import sys

import torch

SIZE = 512


def save(net, path):
    net.eval()
    torch.onnx.export(
        net,
        torch.zeros(1, 3, SIZE, SIZE),
        path,
        input_names=["x"],
        output_names=["y"],
        opset_version=17,
        dynamo=False,
    )


def export(weights, path):
    import segmentation_models_pytorch as smp

    state = torch.load(weights, map_location="cpu", weights_only=True)
    state = state.get("state_dict", state)
    prefix = "model.seg_model."
    net = smp.Unet("resnet34", encoder_weights=None, in_channels=3, classes=19)
    net.load_state_dict(
        {k.removeprefix(prefix): v for k, v in state.items() if k.startswith(prefix)}
    )
    save(net, path)


def tiny(path):
    net = torch.nn.Conv2d(3, 19, 1, bias=False)
    with torch.no_grad():
        net.weight.zero_()
        # Weights of the normalised red, green and blue per channel.
        net.weight[5, :, 0, 0] = torch.tensor([1.0, -1.0, -1.0])  # red: wood
        net.weight[9, :, 0, 0] = torch.tensor([-1.0, 1.0, -1.0])  # green: open
        net.weight[8, :, 0, 0] = torch.tensor([-1.0, -1.0, 1.0])  # blue: vineyard
        net.weight[10, :, 0, 0] = torch.tensor([1.0, 1.0, 1.0])  # white: open
        net.weight[6, :, 0, 0] = torch.tensor([-1.0, -1.0, -1.0])  # black: wood
    save(net, path)


def main(args):
    if len(args) == 3 and args[0] == "export":
        export(args[1], args[2])
    elif len(args) == 2 and args[0] == "tiny":
        tiny(args[1])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
